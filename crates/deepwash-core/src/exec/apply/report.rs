use crate::journal::Outcome;
use crate::model::Size;

pub(super) const NOTHING_FREED: Size = Size::Exact(0);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    pub removed: u32,
    pub trashed: u32,
    pub skipped: u32,
    pub failed: u32,
    pub freed: Size,
    pub free_space_gain: Option<i64>,
    pub cancelled: bool,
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
            free_space_gain: None,
            cancelled: false,
            journal_failure: None,
            journal_turned_off: None,
        }
    }
}

impl Report {
    pub(super) fn count(&mut self, outcome: &Outcome, freed: Size) {
        let counter = match outcome {
            Outcome::Removed => &mut self.removed,
            Outcome::Trashed => &mut self.trashed,
            Outcome::Skipped(_) => &mut self.skipped,
            Outcome::Failed(_) => &mut self.failed,
        };
        *counter += 1;
        self.freed = self.freed + freed;
    }
}
