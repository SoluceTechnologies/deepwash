use deepwash_core::exec::Report;
use deepwash_core::journal::Outcome;
use deepwash_core::model::{Item, State};

use super::document::{Document, ErrorEntry, RemovalTotals, Totals};
use super::entries::{ItemEntry, ResultEntry, SkippedEntry, count_seconds, name_risk};
use crate::cli::Global;
use crate::exit::{Exit, Failure};
use crate::run::Findings;

pub fn describe_run(
    command: &str,
    global: &Global,
    findings: &Findings,
    failure: Option<Failure>,
    exit: Exit,
) -> Document {
    let mut items = Vec::new();
    let mut skipped = Vec::new();
    for item in &findings.plan.items {
        match &item.state {
            State::Available => items.push(describe_item(item, findings)),
            State::Protected(reason) | State::Skipped(reason) => skipped.push(SkippedEntry {
                identity: item.into(),
                reason: reason.clone(),
            }),
        }
    }
    let notes = findings.warnings.iter().chain(&findings.plan.notes);
    Document {
        cancelled: exit == Exit::Cancelled,
        totals: Totals {
            items: items.len(),
            skipped: skipped.len(),
            hidden: findings.plan.hidden.len(),
            ticked: findings.count_ticked(),
            ticked_size: findings.selection.total(&findings.plan).into(),
            removal: findings.report.as_ref().map(describe_removal),
        },
        items,
        skipped,
        notes: notes.cloned().collect(),
        errors: list_errors(findings, failure),
        ..Document::new(Some(command), !global.may_remove())
    }
}

fn describe_item(item: &Item, findings: &Findings) -> ItemEntry {
    ItemEntry {
        identity: item.into(),
        size: item.size.into(),
        last_used: item.last_used.map(count_seconds),
        risk: name_risk(item.risk),
        ticked: findings.selection.holds(item),
        reasons_not_ticked: item.list_reasons_not_ticked().map(Into::into).collect(),
        result: findings.results.get(&item.id).map(ResultEntry::from),
    }
}

fn describe_removal(report: &Report) -> RemovalTotals {
    RemovalTotals {
        removed: report.removed,
        skipped: report.skipped,
        failed: report.failed,
        bytes: report.reported_bytes,
        free_space_gain: report.free_space_gain,
    }
}

fn list_errors(findings: &Findings, failure: Option<Failure>) -> Vec<ErrorEntry> {
    let refused = findings.refused_choices.iter().map(|refused| ErrorEntry {
        id: Some(refused.id.clone()),
        message: refused.reason.clone(),
    });
    let items = findings.plan.items.iter();
    let failed = items.filter_map(|item| match &findings.results.get(&item.id)?.outcome {
        Outcome::Failed(reason) => Some(ErrorEntry {
            id: Some(item.id.clone()),
            message: reason.clone(),
        }),
        _ => None,
    });
    let journal = findings.report.iter().filter_map(|report| {
        let message = report.journal_failure.clone()?;
        Some(ErrorEntry { id: None, message })
    });
    let failure = failure.as_ref().map(ErrorEntry::from);
    refused
        .chain(failed)
        .chain(journal)
        .chain(failure)
        .collect()
}
