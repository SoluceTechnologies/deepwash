use std::io;
use std::path::PathBuf;

use super::candidate::Candidate;
use super::doubt::Doubt;
use super::git::GitAnswer;
use crate::exec::REPOSITORY_MARK;
use crate::model::WhyNotAvailable;
use crate::platform::{Mounts, metadata};
use crate::sanitize::escape_text;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Objection {
    #[error("it holds a Git repository of its own")]
    Repository,
    #[error("it holds a project or a Git repository, so it is more than a cache")]
    Work,
    #[error("it holds files tracked by Git")]
    TrackedFiles,
    #[error("Git does not ignore it, so it may hold work that Git never saved")]
    NotIgnored,
    #[error("'{}' is mounted in it. Unmount it, then scan again", escape_text(.0.as_os_str()))]
    Mount(PathBuf),
    #[error(
        "'{}' is mounted there and could not be read, so the project around it is not known",
        escape_text(.0.as_os_str())
    )]
    ProjectNotRead(PathBuf),
    #[error("it belongs to another user")]
    OtherOwner,
    #[error("nothing shows any more that it can be rebuilt. Scan again")]
    NoMarker,
    #[error("it could not be checked: {0}")]
    Unreadable(String),
    #[error("Git could not say what it tracks there: {0}")]
    GitSilent(String),
    #[error("{0} runs in this project. Close it, then try again")]
    InUse(String),
    #[error("the running programs could not be listed, so this project may be in use")]
    ProgramsUnknown,
    #[error("it changed, and no longer passes the size or the age that you asked for")]
    LeftOut,
    #[error("the run was stopped before this could be checked")]
    Stopped,
    #[error("{0}. Scan again")]
    Doubtful(Doubt),
}

impl Objection {
    pub fn describe(&self) -> WhyNotAvailable {
        let in_short = match self {
            Self::Repository => "a repository",
            Self::Work => "holds a project",
            Self::TrackedFiles => "tracked by Git",
            Self::NotIgnored => "not ignored",
            Self::Mount(_) => "holds a mount",
            Self::OtherOwner => "not yours",
            Self::ProjectNotRead(_) | Self::Unreadable(_) => "cannot be read",
            Self::GitSilent(_) => "no Git answer",
            Self::InUse(_) => "in use",
            Self::ProgramsUnknown => "may be in use",
            Self::NoMarker | Self::LeftOut | Self::Stopped | Self::Doubtful(_) => "not available",
        };
        WhyNotAvailable::new(self.to_string(), in_short)
    }
}

pub fn find_objection(candidate: &Candidate, answer: &GitAnswer) -> Option<Objection> {
    if let Some(file) = &candidate.unread_project_file {
        return Some(Objection::ProjectNotRead(file.to_path_buf()));
    }
    if holds_repository(candidate) {
        return Some(Objection::Repository);
    }
    match answer {
        GitAnswer::Known {
            holds_tracked_files: true,
            ..
        } => Some(Objection::TrackedFiles),
        GitAnswer::Known {
            is_ignored: false, ..
        } if candidate.rule.must_be_ignored => Some(Objection::NotIgnored),
        _ => None,
    }
}

pub fn find_objection_on_disk(candidate: &Candidate, mounts: &Mounts) -> Option<Objection> {
    if candidate.meta.owner_is_me == Some(false) {
        return Some(Objection::OtherOwner);
    }
    let mount = mounts.at_or_below(&candidate.path)?;
    Some(Objection::Mount(mount.to_path_buf()))
}

fn holds_repository(candidate: &Candidate) -> bool {
    match metadata(&candidate.path.join(REPOSITORY_MARK)) {
        Ok(_) => true,
        Err(error) => error.kind() != io::ErrorKind::NotFound,
    }
}
