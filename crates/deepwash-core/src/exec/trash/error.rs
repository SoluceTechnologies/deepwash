#[cfg(unix)]
use std::io;
use std::path::{Path, PathBuf};

use crate::safety::Refusal;
use crate::sanitize::clean_text;

#[derive(Debug, thiserror::Error)]
pub enum TrashError {
    #[error(transparent)]
    Refused(#[from] Refusal),
    #[error(
        "'{}' is on another disk or filesystem than your Trash at '{}', so it was left alone. Move it to the Trash in your file manager, or remove it yourself",
        show(.item),
        show(.trash)
    )]
    #[cfg(unix)]
    OtherFilesystem { item: PathBuf, trash: PathBuf },
    #[error("'{}' cannot go to the Trash, so it was left alone: {reason}", show(.item))]
    NotAccepted { item: PathBuf, reason: String },
    #[error(
        "'{}' was left where it is, because it could not be moved to the Trash: {source}. Check its permissions and those of its folder, and that no program uses it",
        show(.item)
    )]
    #[cfg(unix)]
    NotMoved { item: PathBuf, source: io::Error },
    #[error("'{}' is maybe no longer there: {reason}", show(.item))]
    #[cfg(unix)]
    Unclear { item: PathBuf, reason: String },
}

impl TrashError {
    pub(super) fn refuse(item: &Path, reason: impl Into<String>) -> Self {
        Self::NotAccepted {
            item: item.to_path_buf(),
            reason: reason.into(),
        }
    }

    #[cfg(unix)]
    pub(super) fn left_there(item: &Path, source: impl Into<io::Error>) -> Self {
        Self::NotMoved {
            item: item.to_path_buf(),
            source: source.into(),
        }
    }
}

pub(super) fn show(path: &Path) -> String {
    clean_text(path.as_os_str())
}
