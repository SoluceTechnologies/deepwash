use std::path::PathBuf;

use super::Listing;
use crate::exit::Failure;

#[derive(Debug)]
#[allow(
    clippy::large_enum_variant,
    reason = "news are moved once through a channel, boxing them would buy nothing"
)]
pub enum ExplorerNews {
    Started(PathBuf),
    Opened { request: u64, listing: Listing },
    Ended(Result<Walked, Failure>),
    Revealed(Result<(), String>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExplorerTask {
    Walk,
    Open { request: u64, folder: PathBuf },
    Reveal(PathBuf),
    Copy(String),
}

#[derive(Debug, Default)]
pub struct Walked {
    pub largest: Listing,
    pub oldest: Listing,
    pub is_complete: bool,
}
