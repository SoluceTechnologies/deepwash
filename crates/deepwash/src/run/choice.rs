use std::collections::{HashMap, HashSet};
use std::time::SystemTime;

use deepwash_core::model::{Filters, Item, Plan, Selection, SelectionError, Weight, WhyNotTicked};
use deepwash_core::providers::is_upkeep_report;

use super::applications::list_leftovers_inside;
use super::names::ItemNames;
use super::{Age, EngineSummary, Findings, RefusedChoice};
use crate::cli::ItemChoice;
use crate::exit::Failure;
use crate::out::text::has_nothing_to_say;

const HIDDEN: &str = "it does not pass --min-size or --older-than";
const EXCLUDED: &str = "excluded by --exclude";

pub fn choose(
    findings: &mut Findings,
    choice: &ItemChoice,
    filters: Filters,
    takes_everything: bool,
) -> Result<(), Failure> {
    let names = ItemNames::read(&findings.plan.items);
    let named = names.find_ids(&choice.only)?;
    let selected: Vec<String> = names.find_ids(&choice.select)?;
    let selected: Vec<String> = named.iter().cloned().chain(selected).collect();
    let selected = add_what_is_inside(&findings.plan.items, selected);
    let excluded = names.find_ids(&choice.exclude)?;
    findings.filters = filters;
    findings.takes_everything = takes_everything;
    let plan = &mut findings.plan;
    let engines = &findings.engines;
    plan.hide_items(|item| !passes(&filters, item, engines));
    findings.is_about_named_ones = !named.is_empty();
    if findings.is_about_named_ones {
        let is_shown = |id: &String| selected.contains(id);
        plan.hide_items(|item| !is_shown(&item.id) && !item.blocked_by.iter().any(is_shown));
    }
    let visible = list_ids(plan);
    let mut selection = Selection::preselected(plan);
    selection
        .apply_flags(plan, &[], &excluded)
        .map_err(Failure::refused)?;
    let excluded: HashSet<String> = excluded.into_iter().collect();
    if takes_everything {
        findings.refused_choices = tick_everything_else(plan, &mut selection);
        findings.selection = selection;
        return Ok(());
    }
    let (named, hidden): (Vec<String>, Vec<String>) = selected
        .into_iter()
        .filter(|id| !excluded.contains(id))
        .partition(|id| visible.contains(id));
    let needless = plan.items.iter().filter(|item| has_nothing_to_say(item));
    let needless = needless.filter(|item| !is_upkeep_report(item) && named.contains(&item.id));
    findings.needless_choices = needless.map(|item| item.id.clone()).collect();
    let named: Vec<String> = named
        .into_iter()
        .filter(|id| !findings.needless_choices.contains(id))
        .collect();
    let refused = selection.tick_what_may_go(plan, &named);
    let refused = refused.into_iter().map(report_refusal);
    findings.refused_choices = hidden
        .into_iter()
        .map(refuse_hidden)
        .chain(refused)
        .collect();
    findings.selection = selection;
    Ok(())
}

fn add_what_is_inside(items: &[Item], mut selected: Vec<String>) -> Vec<String> {
    let around = items.iter().filter(|item| selected.contains(&item.id));
    let inside = around.flat_map(|item| list_leftovers_inside(items, item));
    let inside: Vec<String> = inside
        .map(|position| items[position].id.clone())
        .filter(|id| !selected.contains(id))
        .collect();
    selected.extend(inside);
    selected
}

fn passes(filters: &Filters, item: &Item, engines: &[EngineSummary]) -> bool {
    match Age::read(item, engines) {
        Age::Known { last_used, now } => filters.accept(item.size, Some(last_used), now),
        Age::Unknown(_) => filters.accept(item.size, None, SystemTime::UNIX_EPOCH),
    }
}

fn tick_everything_else(plan: &mut Plan, selection: &mut Selection) -> Vec<RefusedChoice> {
    let named: Vec<String> = plan.items.iter().map(|item| item.id.clone()).collect();
    let refused = selection.tick_what_may_go(plan, &named);
    let is_blocked =
        |(_, error): &(String, SelectionError)| matches!(error, SelectionError::Blocked { .. });
    let (blocked, refused): (Vec<_>, Vec<_>) = refused.into_iter().partition(is_blocked);
    let mut blocked: HashMap<String, SelectionError> = blocked.into_iter().collect();
    for item in &mut plan.items {
        if let Some(SelectionError::Blocked { blockers, .. }) = blocked.remove(&item.id) {
            let reason = format!("what uses it stays: {}", blockers.join(", "));
            note_decision(item, reason);
        }
    }
    let is_unavailable =
        |error: &SelectionError| matches!(error, SelectionError::Unavailable { .. });
    let unexpected = refused
        .into_iter()
        .filter(|(_, error)| !is_unavailable(error));
    unexpected.map(report_refusal).collect()
}

fn report_refusal((id, error): (String, SelectionError)) -> RefusedChoice {
    let reason = error.explain(&id);
    RefusedChoice { id, reason }
}

fn refuse_hidden(id: String) -> RefusedChoice {
    let reason = HIDDEN.into();
    RefusedChoice { id, reason }
}

pub fn note_what_stays(findings: &mut Findings) {
    let mut reasons = findings.selection.explain_what_stays(&findings.plan);
    for item in &mut findings.plan.items {
        if let Some(reason) = reasons.remove(&item.id) {
            note_decision(item, reason);
        }
        if findings.selection.excludes(item) {
            note_decision(item, EXCLUDED.into());
        }
    }
}

fn note_decision(item: &mut Item, reason: String) {
    let reason = WhyNotTicked::new(reason, Weight::Decided);
    item.reasons_not_ticked.insert(0, reason);
}

fn list_ids(plan: &Plan) -> HashSet<String> {
    plan.items.iter().map(|item| item.id.clone()).collect()
}
