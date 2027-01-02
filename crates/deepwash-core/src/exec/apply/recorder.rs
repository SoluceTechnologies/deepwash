use std::path::Path;
use std::sync::mpsc::Sender;
use std::sync::{Mutex, OnceLock};

use super::blockers::Blockers;
use super::gone::Gone;
use super::panics::turn_panic_into_failure;
use super::path_items::goes_to_the_trash;
use super::report::NOTHING_FREED;
use super::unfinished::Unfinished;
use super::{ApplyEvent, Report};
use crate::journal::{Journal, Outcome};
use crate::model::{CancelToken, Item, Plan, Size};
use crate::safety::SecondLook;
use crate::scan::locking::lock;

const GO_ON_WITHOUT_JOURNAL: &str =
    "To remove all the same, without writing what was removed, add --no-journal";
const FREE_SPACE_FIRST: &str = "If the disk is full, free some space first, then try again";

pub struct Recorder<'run, 'lock> {
    journal: Mutex<&'run mut Journal<'lock>>,
    journal_failure: OnceLock<String>,
    goes_on_without_journal: bool,
    cancel: &'run CancelToken,
    blockers: Blockers<'run>,
    events: Sender<ApplyEvent>,
    report: Mutex<Report>,
}

impl<'run, 'lock> Recorder<'run, 'lock> {
    pub fn new(
        plan: &'run Plan,
        journal: &'run mut Journal<'lock>,
        goes_on_without_journal: bool,
        cancel: &'run CancelToken,
        events: Sender<ApplyEvent>,
    ) -> Self {
        Self {
            journal: Mutex::new(journal),
            journal_failure: OnceLock::new(),
            goes_on_without_journal,
            cancel,
            blockers: Blockers::new(plan),
            events,
            report: Mutex::default(),
        }
    }

    pub fn cancel(&self) -> &CancelToken {
        self.cancel
    }

    pub fn has_removed(&self, id: &str) -> bool {
        self.blockers.has_removed(id)
    }

    pub fn is_held_back(&self, item: &Item) -> bool {
        self.cancel.is_cancelled() || self.blockers.explain_what_blocks(item).is_some()
    }

    pub fn process(&self, item: &Item, remove: impl FnOnce() -> Result<Gone, Unfinished>) {
        if self.cancel.is_cancelled() {
            lock(&self.report).cancelled = true;
            return self.skip(&item.id, "the run was cancelled before it started");
        }
        if let Some(reason) = self.blockers.explain_what_blocks(item) {
            return self.skip(&item.id, &reason);
        }
        if let Err(reason) = self.write_begin(item) {
            return self.finish(&item.id, Outcome::Failed(reason), NOTHING_FREED);
        }
        self.send(ApplyEvent::Started(item.id.clone()));
        let (outcome, size) = match turn_panic_into_failure(remove) {
            Ok(gone) => {
                self.blockers.note_removed(&item.id);
                if matches!(gone, Gone::AfterARestart(_)) {
                    let label = item.label.clone();
                    lock(&self.report).restart_needed_by.push(label);
                }
                gone.describe()
            }
            Err(unfinished) => (unfinished.outcome, unfinished.freed),
        };
        self.write_end(item, &outcome, size);
        self.finish(&item.id, outcome, size);
    }

    pub fn look_again(&self, item: &Item, look: impl FnOnce() -> SecondLook) {
        let seen = turn_panic_into_failure(|| Ok(look()));
        let mut report = lock(&self.report);
        let labels = match seen.unwrap_or(SecondLook::NotPossible) {
            SecondLook::AsBefore => return,
            SecondLook::Changed => &mut report.changed_on_the_way,
            SecondLook::NotPossible => &mut report.not_looked_at_again,
        };
        labels.push(item.label.clone());
    }

    fn write_begin(&self, item: &Item) -> Result<(), String> {
        let mut journal = lock(&self.journal);
        if let Some(failure) = self.journal_failure.get() {
            return self.accept_loss(item, &format!("it was not started, because {failure}"));
        }
        let Err(error) = journal.begin(item) else {
            return Ok(());
        };
        if self.goes_on_without_journal {
            let _ = self.journal_failure.set(error.to_string());
        }
        let what = if goes_to_the_trash(item) {
            "moved"
        } else {
            "removed"
        };
        self.accept_loss(item, &format!("nothing was {what}, because {error}"))
    }

    fn accept_loss(&self, item: &Item, reason: &str) -> Result<(), String> {
        if self.goes_on_without_journal {
            return Ok(());
        }
        let advice = if goes_to_the_trash(item) {
            FREE_SPACE_FIRST
        } else {
            GO_ON_WITHOUT_JOURNAL
        };
        Err(format!("{reason}. {advice}"))
    }

    fn write_end(&self, item: &Item, outcome: &Outcome, freed: Size) {
        let mut journal = lock(&self.journal);
        if self.goes_on_without_journal && self.journal_failure.get().is_some() {
            return;
        }
        if let Err(error) = journal.end(item, outcome, freed) {
            let _ = self.journal_failure.set(error.to_string());
        }
    }

    pub fn skip(&self, id: &str, reason: &str) {
        self.finish(id, Outcome::Skipped(reason.to_string()), NOTHING_FREED);
    }

    pub fn conclude(self, free_space_gain: Option<i64>, trash: Option<&Path>) -> Report {
        let failure = self.journal_failure.into_inner();
        let (journal_turned_off, journal_failure) = if self.goes_on_without_journal {
            (failure, None)
        } else {
            (None, failure)
        };
        let counted = lock(&self.report).clone();
        Report {
            free_space_gain,
            journal_failure,
            journal_turned_off,
            in_trash_at: trash.filter(|_| counted.trashed > 0).map(Into::into),
            ..counted
        }
    }

    fn finish(&self, id: &str, outcome: Outcome, size: Size) {
        lock(&self.report).count(&outcome, size);
        let freed = outcome.count_as_freed(size);
        self.send(ApplyEvent::Finished {
            id: id.to_string(),
            outcome,
            freed,
        });
    }

    fn send(&self, event: ApplyEvent) {
        let _ = self.events.send(event);
    }
}
