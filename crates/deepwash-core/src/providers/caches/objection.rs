use super::doubt::Doubt;
use super::places::Remark;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Objection {
    #[error("{0} is running. Close it, then scan again")]
    Running(String),
    #[error("{0} runs in this folder. Close it, then scan again")]
    RunsInside(String),
    #[error("the running programs could not be listed, so its program may be running. Scan again")]
    ProgramsUnknown,
    #[error(
        "needs permission: allow Full Disk Access for this terminal in System Settings, Privacy & Security"
    )]
    NeedsPermission,
    #[error("the link to the version in use could not be followed, so this may be that one: {0}")]
    CurrentUnknown(String),
    #[error("no cleanup rule offers it any more. Scan again")]
    NotOffered,
    #[error("it is now a version that stays: the one in use, or one of the newest. Scan again")]
    VersionThatStays,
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
