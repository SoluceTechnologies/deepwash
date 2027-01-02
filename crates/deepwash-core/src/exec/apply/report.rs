use std::path::PathBuf;

use crate::journal::Outcome;
use crate::model::Size;

pub(super) const NOTHING_FREED: Size = Size::Exact(0);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StillThere {
    NotSelected(PathBuf),
    Refused { path: PathBuf, reason: String },
    NotShown(PathBuf),
    NotLookedAt(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    pub removed: u32,
    pub trashed: u32,
    pub skipped: u32,
    pub failed: u32,
    pub freed: Size,
    pub in_trash: Size,
    pub in_trash_at: Option<PathBuf>,
    pub changed_on_the_way: Vec<String>,
    pub not_looked_at_again: Vec<String>,
    pub free_space_gain: Option<i64>,
    pub cancelled: bool,
    pub restart_needed_by: Vec<String>,
    pub still_there: Vec<StillThere>,
    pub journal_failure: Option<String>,
    pub journal_turned_off: Option<String>,
}

impl Default for Report {
    fn default() -> Self {
        Self {
            removed: 0,
            trashed: 0,
            skipped: 0,
            failed: 0,
            freed: NOTHING_FREED,
            in_trash: NOTHING_FREED,
            in_trash_at: None,
            changed_on_the_way: Vec::new(),
            not_looked_at_again: Vec::new(),
            free_space_gain: None,
            cancelled: false,
            restart_needed_by: Vec::new(),
            still_there: Vec::new(),
            journal_failure: None,
            journal_turned_off: None,
        }
    }
}

impl Report {
    pub(super) fn count(&mut self, outcome: &Outcome, size: Size) {
        let (counter, total) = match outcome {
            Outcome::Removed => (&mut self.removed, &mut self.freed),
            Outcome::Trashed => (&mut self.trashed, &mut self.in_trash),
            Outcome::Skipped(_) => (&mut self.skipped, &mut self.freed),
            Outcome::Failed(_) => (&mut self.failed, &mut self.freed),
        };
        *counter += 1;
        *total = *total + size;
    }
}
