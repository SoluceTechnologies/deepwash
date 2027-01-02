use std::path::PathBuf;

use deepwash_core::providers::analyze::Marked;

use super::Listing;
use crate::commands::Allowed;
use crate::exit::Failure;

#[derive(Debug)]
#[allow(
    clippy::large_enum_variant,
    reason = "news are moved once through a channel, boxing them would buy nothing"
)]
pub enum ExplorerNews {
    Started {
        walk: u64,
        root: PathBuf,
    },
    Opened {
        request: u64,
        listing: Listing,
    },
    Ended {
        walk: u64,
        outcome: Result<Walked, Failure>,
    },
    Judged {
        mark: Box<Marked>,
        answer: Result<Allowed, String>,
    },
    GateWaits,
    Revealed(Result<(), String>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExplorerTask {
    Walk { walk: u64, marked: Vec<Marked> },
    Open { request: u64, folder: PathBuf },
    AskTheGate { root: PathBuf, mark: Box<Marked> },
    Reveal(PathBuf),
    Copy(String),
}

#[derive(Debug, Default)]
pub struct Walked {
    pub root: PathBuf,
    pub largest: Listing,
    pub oldest: Listing,
    pub marked: Vec<Marked>,
}
