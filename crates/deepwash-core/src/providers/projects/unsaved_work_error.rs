use std::path::{Path, PathBuf};

use super::git::GitSilence;
use super::version_control::WorkingCopy;
use crate::sanitize::escape_text;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum UnsavedWork {
    #[error(
        "it is a part of the history of a Git repository, whose files would stay without it. Use your file manager for it"
    )]
    History,
    #[error(
        "'{}' is the history of a Git repository, kept apart from its files, and nobody can say here what still uses it. Use your file manager for it",
        show(.0)
    )]
    HistoryApart(PathBuf),
    #[error(
        "other working folders use the history of '{}', and 'git worktree list' names them there. Use your file manager for it",
        show(.0)
    )]
    UsedByOthers(PathBuf),
    #[error(
        "a change of '{file}' may not be committed in '{}'. Commit it, or run 'git status' there when nothing changed, then press r and select it again. Otherwise, use your file manager for it",
        show(.repository)
    )]
    NotCommitted { repository: PathBuf, file: String },
    #[error(
        "'{file}' was never added to Git in '{}', so it is saved nowhere else. Commit it first, then press r and select it again. Otherwise, use your file manager for it",
        show(.repository)
    )]
    NeverAdded { repository: PathBuf, file: String },
    #[error(
        "'{}' is a working copy of {system}, and nobody can say here whether everything in it was saved. Use your file manager for it",
        show(.folder)
    )]
    OtherSystem {
        folder: PathBuf,
        system: &'static str,
    },
    #[error(
        "nothing was committed yet in '{}'. Commit its files first, then press r and select it again. Otherwise, use your file manager for it",
        show(.0)
    )]
    NothingCommitted(PathBuf),
    #[error("Git could not say whether everything in '{}' was saved: {reason}. Use your file manager for it", show(.repository))]
    GitSilent { repository: PathBuf, reason: String },
    #[error("a part of it could not be read, so it may hold work that was saved nowhere")]
    NotRead,
}

impl UnsavedWork {
    pub fn silent(repository: &Path, silence: &GitSilence) -> Self {
        if matches!(silence, GitSilence::NothingCommitted) {
            return Self::NothingCommitted(repository.to_path_buf());
        }
        Self::GitSilent {
            repository: repository.to_path_buf(),
            reason: silence.to_string(),
        }
    }
}

impl From<WorkingCopy> for UnsavedWork {
    fn from(copy: WorkingCopy) -> Self {
        Self::OtherSystem {
            folder: copy.folder.to_path_buf(),
            system: copy.system,
        }
    }
}

fn show(path: &Path) -> String {
    escape_text(path.as_os_str())
}
