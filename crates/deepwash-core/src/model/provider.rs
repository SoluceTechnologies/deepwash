use std::path::PathBuf;
use std::sync::mpsc::Sender;
use std::time::SystemTime;

use super::{CancelToken, Item, Plan, Size, Tool, WhyNotTicked};

#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(
    clippy::large_enum_variant,
    reason = "items are moved once through a channel, boxing them would buy nothing"
)]
pub enum ScanEvent {
    Seen(Item),
    Waits(String),
    Item(Item),
    Sized {
        id: String,
        size: Size,
        last_used: Option<SystemTime>,
        preselected: bool,
        added_reasons: Vec<WhyNotTicked>,
    },
    Progress {
        entries: u64,
    },
    Note(String),
    Missed(String),
}

#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ProviderError {
    #[error("{reason}. {next_step}")]
    Unavailable { reason: String, next_step: String },
    #[error("{0}")]
    Refused(String),
    #[error("cancelled")]
    Cancelled,
    #[error("{0}")]
    Other(String),
}

pub trait Provider {
    fn tool(&self) -> Tool;
    fn scan(&self, cancel: &CancelToken, events: &Sender<ScanEvent>) -> Result<(), ProviderError>;

    fn list_what_was_not_shown(
        &self,
        _plan: &Plan,
        _gone: &[String],
        _cancel: &CancelToken,
    ) -> Result<Vec<PathBuf>, String> {
        Ok(Vec::new())
    }
}
