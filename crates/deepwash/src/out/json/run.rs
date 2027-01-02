use std::collections::HashSet;
use std::path::Path;

use deepwash_core::exec::{Report, StillThere};
use deepwash_core::journal::Outcome;
use deepwash_core::model::{Item, State};

use deepwash_core::sanitize::escape_text;

use super::document::{Document, ErrorEntry, RemovalTotals, StillThereEntry, Totals};
use super::engine::EngineEntry;
use super::entries::{Identity, ItemEntry, ResultEntry, SkippedEntry, count_seconds, name_risk};
use crate::cli::Global;
use crate::exit::{Exit, Failure};
use crate::out::text::WHAT_WAS_NOT_LOOKED_AT;
use crate::run::{Findings, is_an_application};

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
                identity: Identity::describe(item, &findings.engines),
                size: item.size.into(),
                reason: reason.text.clone(),
            }),
        }
    }
    let is_incomplete = findings.plan.is_incomplete || failure.is_some();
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
        engines: describe_engines(findings),
        items,
        skipped,
        notes: notes
            .cloned()
            .chain(say_what_was_not_looked_at(findings))
            .collect(),
        errors: list_errors(findings, failure),
        dry_run: Some(!global.may_remove()),
        incomplete: Some(is_incomplete),
        ..Document::new(Some(command))
    }
}

fn describe_engines(findings: &Findings) -> Option<Vec<EngineEntry>> {
    let engines = findings.engines.iter().map(EngineEntry::from);
    (!findings.engines.is_empty()).then(|| engines.collect())
}

fn describe_item(item: &Item, findings: &Findings) -> ItemEntry {
    let date = item.last_used.map(count_seconds);
    let is_folder = item.find_path().is_some() && !is_an_application(item);
    let result = findings.results.get(&item.id);
    ItemEntry {
        identity: Identity::describe(item, &findings.engines),
        size: item.size.into(),
        last_changed: date.filter(|_| is_folder),
        last_used: date.filter(|_| !is_folder),
        risk: name_risk(item.risk),
        ticked: findings.selection.holds(item),
        reasons_not_ticked: item.list_reasons_not_ticked().map(Into::into).collect(),
        result: result.map(|result| ResultEntry::describe(result, findings.way_out)),
    }
}

fn describe_removal(report: &Report) -> RemovalTotals {
    let trash = report.in_trash_at.as_deref();
    RemovalTotals {
        removed: report.removed,
        trashed: report.trashed,
        skipped: report.skipped,
        failed: report.failed,
        freed: report.freed.into(),
        free_space_gain: report.free_space_gain,
        in_trash_at: trash.and_then(Path::to_str).map(str::to_string),
        restart_needed_by: report.restart_needed_by.clone(),
        still_there: report
            .still_there
            .iter()
            .filter_map(name_what_is_still_there)
            .collect(),
    }
}

fn say_what_was_not_looked_at(findings: &Findings) -> Option<String> {
    let mut still_there = findings
        .report
        .iter()
        .flat_map(|report| &report.still_there);
    still_there.find_map(|one| match one {
        StillThere::NotLookedAt(problem) => Some(format!("{WHAT_WAS_NOT_LOOKED_AT}: {problem}")),
        _ => None,
    })
}

fn name_what_is_still_there(still_there: &StillThere) -> Option<StillThereEntry> {
    let (path, was_shown, reason) = match still_there {
        StillThere::NotSelected(path) => (path, true, None),
        StillThere::Refused { path, reason } => (path, true, Some(reason.clone())),
        StillThere::NotShown(path) => (path, false, None),
        StillThere::NotLookedAt(_) => return None,
    };
    Some(StillThereEntry {
        path: escape_text(path.as_os_str()),
        was_shown,
        reason,
    })
}

fn list_errors(findings: &Findings, failure: Option<Failure>) -> Vec<ErrorEntry> {
    let refused = findings.refused_choices.iter().map(|refused| ErrorEntry {
        id: Some(refused.id.clone()),
        message: refused.reason.clone(),
    });
    let kept = list_kept_items(findings);
    let journal = findings.report.iter().filter_map(|report| {
        let message = report.journal_failure.clone()?;
        Some(ErrorEntry { id: None, message })
    });
    let failure = failure.as_ref().map(ErrorEntry::from);
    refused.chain(kept).chain(journal).chain(failure).collect()
}

fn list_kept_items(findings: &Findings) -> Vec<ErrorEntry> {
    let find_result = |item: &Item| Some(&findings.results.get(&item.id)?.outcome);
    let items = findings.plan.items.iter();
    let is_gone =
        |item: &&Item| matches!(find_result(item), Some(Outcome::Removed | Outcome::Trashed));
    let gone: Vec<&Item> = items.clone().filter(is_gone).collect();
    let gone_paths: HashSet<&Path> = gone.iter().filter_map(|item| item.find_path()).collect();
    let went_with_another = |item: &Item| {
        let mut folders = item.find_path().into_iter().flat_map(Path::ancestors);
        let mut gone = gone.iter();
        folders.any(|folder| gone_paths.contains(folder))
            || gone.any(|other| other.target.takes_the_application_of(&item.target))
    };
    let kept = items.filter_map(|item| match find_result(item)? {
        Outcome::Skipped(_) if went_with_another(item) => None,
        Outcome::Skipped(reason) | Outcome::Failed(reason) => Some(ErrorEntry {
            id: Some(item.id.clone()),
            message: reason.clone(),
        }),
        Outcome::Removed | Outcome::Trashed => None,
    });
    kept.collect()
}
