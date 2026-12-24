use crate::journal::Outcome;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Report {
    pub removed: u32,
    pub trashed: u32,
    pub skipped: u32,
    pub failed: u32,
    pub reported_bytes: u64,
    pub free_space_gain: Option<i64>,
    pub cancelled: bool,
    pub journal_failure: Option<String>,
    pub journal_turned_off: Option<String>,
}

impl Report {
    pub(super) fn count(&mut self, outcome: &Outcome, bytes: u64) {
        let counter = match outcome {
            Outcome::Removed => &mut self.removed,
            Outcome::Trashed => &mut self.trashed,
            Outcome::Skipped(_) => &mut self.skipped,
            Outcome::Failed(_) => &mut self.failed,
        };
        *counter += 1;
        self.reported_bytes = self.reported_bytes.saturating_add(bytes);
    }
}
