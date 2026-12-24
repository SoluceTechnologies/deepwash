use std::time::Duration;

use crate::sanitize::clean_text;

#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum EngineError {
    #[error("the container engine refused: {}", clean_text(.message.as_ref()))]
    Refused { message: String },
    #[error(
        "the container engine cannot be reached: {}. Check that it is running, then try again",
        clean_text(.message.as_ref())
    )]
    Unreachable { message: String },
    #[error(
        "no container engine answers at '{}'. Start it, then try again",
        clean_text(.host.as_ref())
    )]
    NotRunning { host: String },
    #[error(
        "you may not use the container engine at '{}'. Ask for access to it (on Linux, the group that owns this file gives it, and is as powerful as root), or use a rootless engine",
        clean_text(.host.as_ref())
    )]
    PermissionDenied { host: String },
    #[error(
        "'{}' cannot be used: {reason}",
        clean_text(.host.as_ref())
    )]
    Unsupported { host: String, reason: &'static str },
    #[error(
        "the container engine did not answer within {} s. Try again when it is less busy, or restart it",
        .limit.as_secs_f64()
    )]
    TooSlow { limit: Duration },
    #[error(
        "the answer of the container engine was not understood: {}. Check that this address is a container engine, and that it is up to date",
        clean_text(.message.as_ref())
    )]
    UnexpectedAnswer { message: String },
    #[error(
        "the connection to the container engine was lost before its whole answer came: {}. Check that the engine still runs, then try again",
        clean_text(.message.as_ref())
    )]
    ConnectionLost { message: String },
    #[error("the container engine does not know it any more")]
    NotFound,
    #[error(
        "the container engine keeps it, because it is in use or already being removed: {}. Remove what uses it first, then scan again",
        clean_text(.message.as_ref())
    )]
    Busy { message: String },
    #[error(
        "the container engine reported a failure, so it may be partly or wholly gone: {}. Scan again to see what is left",
        clean_text(.message.as_ref())
    )]
    FailedMeanwhile { message: String },
    #[error(
        "it is not known whether it was removed, because the request was sent and no usable answer came back: {cause}. Scan again to see what is left"
    )]
    OutcomeUnknown { cause: Box<EngineError> },
    #[error(
        "'{}' cannot be written in a request to the container engine, so nothing was removed. Remove it with the program of the engine",
        clean_text(.name.as_ref())
    )]
    UnusableName { name: String },
    #[error(
        "'{}' was not checked for this removal, so nothing was removed. This is a defect in Deepwash, please report it",
        clean_text(.name.as_ref())
    )]
    NotCleared { name: String },
    #[error(
        "another container engine took the place of the first one at '{}'. Scan again",
        clean_text(.host.as_ref())
    )]
    Replaced { host: String },
    #[error("the question to the container engine was cancelled")]
    Cancelled,
}

impl EngineError {
    pub fn may_have_removed_something(&self) -> bool {
        matches!(
            self,
            Self::FailedMeanwhile { .. } | Self::OutcomeUnknown { .. }
        )
    }
}
