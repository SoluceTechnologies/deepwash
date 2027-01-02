use std::io;

use crate::safety::GateError;
use crate::scan::WalkerError;

#[derive(Debug, thiserror::Error)]
pub enum ApplyError {
    #[error(
        "nothing was removed, because the mounted filesystems cannot be listed: {0}. Try again"
    )]
    UnknownMounts(#[source] io::Error),
    #[error("nothing was removed: {0}")]
    NoGate(#[from] GateError),
    #[error("nothing was removed: {0}")]
    NoWalker(#[from] WalkerError),
}
