use std::ffi::OsString;
use std::path::PathBuf;

use super::doubt::Doubt;
use super::listing::Problem;
use super::places::Remark;
use crate::model::WhyNotAvailable;
use crate::safety::explain_an_only_copy;
use crate::sanitize::escape_text;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Objection {
    #[error("{0} is running. Close it, then try again")]
    Running(String),
    #[error("{0} runs in this folder. Close it, then try again")]
    RunsInside(String),
    #[error("the running programs could not be listed, so its program may be running. Scan again")]
    ProgramsUnknown,
    #[error(
        "needs permission: allow Full Disk Access for this terminal in System Settings, Privacy & Security"
    )]
    NeedsPermission,
    #[error("the link to the version in use could not be followed, so this may be that one: {0}")]
    CurrentUnknown(String),
    #[error("{0}")]
    CannotRun(String),
    #[error("the command, or what it would remove, is no longer what was shown. Scan again")]
    CommandChanged,
    #[error("what its command would remove is not known: {0}. Scan again")]
    CommandUnknown(String),
    #[error("something was put in the Trash or taken out of it since it was shown. Scan again")]
    TrashChanged,
    #[error("no cleanup rule offers it any more. Scan again")]
    NotOffered,
    #[error(
        "it must stay: it is the version in use, one of the newest, or a name that a cleanup rule keeps. Scan again"
    )]
    MustStay,
    #[error(
        "it is or holds '{}', which must stay: a cleanup rule keeps it, or it is the version in use",
        escape_text(.0.as_os_str())
    )]
    HoldsWhatStays(PathBuf),
    #[error("{}", explain_an_only_copy(.0))]
    HoldsAnOnlyCopy(OsString),
    #[error("it could not be read: {0}")]
    Unreadable(String),
    #[error("{0}")]
    LeftOutByTheScan(Remark),
    #[error("the run was stopped before this could be checked")]
    Stopped,
    #[error("it changed, and no longer passes the size or the age that you asked for")]
    LeftOutByTheFilters,
    #[error("{0}. Scan again")]
    Doubtful(Doubt),
}

impl Objection {
    pub fn describe(&self) -> WhyNotAvailable {
        let in_short = match self {
            Self::Running(_) | Self::RunsInside(_) => "in use",
            Self::ProgramsUnknown | Self::CurrentUnknown(_) => "may be in use",
            Self::NeedsPermission => "no permission",
            Self::MustStay | Self::HoldsWhatStays(_) => "must stay",
            Self::HoldsAnOnlyCopy(_) => "may be unique",
            Self::Unreadable(_) => "cannot be read",
            Self::CannotRun(_)
            | Self::CommandChanged
            | Self::CommandUnknown(_)
            | Self::TrashChanged
            | Self::NotOffered
            | Self::LeftOutByTheScan(_)
            | Self::Stopped
            | Self::LeftOutByTheFilters
            | Self::Doubtful(_) => "not available",
        };
        WhyNotAvailable::new(self.to_string(), in_short)
    }
}

impl From<Problem> for Objection {
    fn from(problem: Problem) -> Self {
        match problem {
            Problem::Missing => Self::NotOffered,
            Problem::NeedsPermission => Self::NeedsPermission,
            Problem::OnARemoteMount(mount) => Self::LeftOutByTheScan(Remark::RemoteMount(mount)),
            Problem::Unreadable(reason) => Self::Unreadable(reason),
        }
    }
}
