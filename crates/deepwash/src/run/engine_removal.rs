use std::sync::mpsc;

use deepwash_core::config::load;
use deepwash_core::exec::{ApplyEvent, Report};
use deepwash_core::journal::{Journal, Outcome};
use deepwash_core::model::{Item, Plan, Selection, Size, Target};
use deepwash_core::providers::docker::Engine;

use super::Findings;
use super::removal::{Done, Removal};
use crate::exit::Failure;

pub fn remove_from_engines(
    removal: &mut Removal,
    findings: &Findings,
    engines: &[Engine],
) -> Result<Done, Failure> {
    let mut so_far: Option<Done> = None;
    for engine in engines {
        let plan = keep_objects_of(&findings.plan, &engine.endpoint().host);
        let selection = findings.selection.keep_only(&plan);
        if !plan.items.iter().any(|item| selection.holds(item)) {
            continue;
        }
        let loaded = load(&removal.session.dirs);
        let Some(before) = so_far.as_mut() else {
            so_far = Some(removal.apply(&loaded, &plan, &selection, Vec::new(), Some(engine))?);
            continue;
        };
        if before.report.journal_turned_off.is_some() {
            *removal.journal = Journal::disabled();
        }
        let next = match &before.report.journal_failure {
            Some(failure) => {
                let reason = format!(
                    "it was not started, because {failure}. To go on without writing this run down, add --no-journal"
                );
                removal.leave_alone(&plan, &selection, &reason)
            }
            None => removal
                .apply(&loaded, &plan, &selection, Vec::new(), Some(engine))
                .unwrap_or_else(|failure| removal.leave_alone(&plan, &selection, &failure.message)),
        };
        before.add(next);
    }
    Ok(so_far.unwrap_or_default())
}

fn keep_objects_of(plan: &Plan, address: &str) -> Plan {
    let is_there = |item: &&Item| match &item.target {
        Target::Docker { engine, .. } => engine == address,
        Target::Path { .. } | Target::Owner { .. } | Target::Report { .. } => false,
    };
    Plan {
        items: plan.items.iter().filter(is_there).cloned().collect(),
        ..Plan::default()
    }
}

impl Removal<'_, '_> {
    fn leave_alone(&mut self, plan: &Plan, selection: &Selection, reason: &str) -> Done {
        let (sender, events) = mpsc::channel();
        let mut report = Report::default();
        for item in plan.items.iter().filter(|item| selection.holds(item)) {
            report.failed += 1;
            let _ = sender.send(ApplyEvent::Finished {
                id: item.id.clone(),
                outcome: Outcome::Failed(reason.into()),
                freed: Size::Exact(0),
            });
        }
        drop(sender);
        let results = self.observer.follow_removal(plan, self.cancel, &events);
        Done { report, results }
    }
}

impl Done {
    fn add(&mut self, next: Self) {
        let Report {
            removed,
            trashed,
            skipped,
            failed,
            freed,
            in_trash,
            in_trash_at: _,
            changed_on_the_way,
            not_looked_at_again,
            free_space_gain: _,
            cancelled,
            restart_needed_by,
            still_there,
            journal_failure,
            journal_turned_off,
        } = next.report;
        let report = &mut self.report;
        report.removed += removed;
        report.trashed += trashed;
        report.skipped += skipped;
        report.failed += failed;
        report.freed = report.freed + freed;
        report.in_trash = report.in_trash + in_trash;
        report.changed_on_the_way.extend(changed_on_the_way);
        report.not_looked_at_again.extend(not_looked_at_again);
        report.cancelled |= cancelled;
        report.restart_needed_by.extend(restart_needed_by);
        report.still_there.extend(still_there);
        report.journal_failure = report.journal_failure.take().or(journal_failure);
        report.journal_turned_off = report.journal_turned_off.take().or(journal_turned_off);
        self.results.extend(next.results);
    }
}
