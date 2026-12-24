use deepwash_core::exec::Report;
use deepwash_core::journal::{Journal, Outcome};
use deepwash_core::model::{Item, Plan, Selection, Size, Target};
use deepwash_core::providers::docker::Engine;

use super::removal::{Done, Removal};
use super::{Findings, ItemResult};
use crate::exit::Failure;
use crate::out::text::describe_result;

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
        let Some(before) = so_far.as_mut() else {
            so_far = Some(removal.apply(&plan, &selection, Vec::new(), Some(engine))?);
            continue;
        };
        if before.report.journal_turned_off.is_some() {
            *removal.journal = Journal::disabled();
        }
        let next = match &before.report.journal_failure {
            Some(failure) => {
                let reason = format!(
                    "it was not started, because {failure}. To remove all the same, without writing what was removed, add --no-journal"
                );
                removal.leave_alone(&plan, &selection, &reason)
            }
            None => removal
                .apply(&plan, &selection, Vec::new(), Some(engine))
                .unwrap_or_else(|failure| removal.leave_alone(&plan, &selection, &failure.message)),
        };
        before.add(next);
    }
    Ok(so_far.unwrap_or_default())
}

fn keep_objects_of(plan: &Plan, address: &str) -> Plan {
    let is_there = |item: &&Item| match &item.target {
        Target::Docker { engine, .. } => engine == address,
        Target::Path { .. } => false,
    };
    Plan {
        items: plan.items.iter().filter(is_there).cloned().collect(),
        ..Plan::default()
    }
}

impl Removal<'_, '_, '_> {
    fn leave_alone(&mut self, plan: &Plan, selection: &Selection, reason: &str) -> Done {
        let mut done = Done::default();
        for item in plan.items.iter().filter(|item| selection.holds(item)) {
            let result = ItemResult {
                outcome: Outcome::Failed(reason.into()),
                freed: Size::Exact(0),
            };
            if !self.console.writes_json {
                let painter = self.console.painter;
                let text = describe_result(&item.id, Some(&item.label), &result, painter);
                let _ = self.console.show(&text);
            }
            done.report.failed += 1;
            done.results.insert(item.id.clone(), result);
        }
        done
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
            free_space_gain: _,
            cancelled,
            journal_failure,
            journal_turned_off,
        } = next.report;
        let report = &mut self.report;
        report.removed += removed;
        report.trashed += trashed;
        report.skipped += skipped;
        report.failed += failed;
        report.freed = report.freed + freed;
        report.cancelled |= cancelled;
        report.journal_failure = report.journal_failure.take().or(journal_failure);
        report.journal_turned_off = report.journal_turned_off.take().or(journal_turned_off);
        self.results.extend(next.results);
    }
}
