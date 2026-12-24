use std::collections::HashSet;
use std::time::SystemTime;

use deepwash_core::model::{Filters, NOT_TICKED, Plan, Selection};

use super::names::ItemNames;
use super::{Findings, RefusedChoice};
use crate::cli::ItemChoice;
use crate::exit::Failure;

const HIDDEN: &str = "it does not pass --min-size or --older-than";
const EXCLUDED: &str = "excluded by --exclude";

pub fn choose(
    findings: &mut Findings,
    choice: &ItemChoice,
    filters: Filters,
) -> Result<(), Failure> {
    let names = ItemNames::read(&findings.plan.items);
    let selected = names.find_ids(&choice.select)?;
    let excluded = names.find_ids(&choice.exclude)?;
    let plan = &mut findings.plan;
    let now = SystemTime::now();
    plan.hide_items(|item| !filters.accept(item.size, item.last_used, now));
    let visible = list_ids(plan);
    let mut selection = Selection::preselected(plan);
    selection
        .apply_flags(plan, &[], &excluded)
        .map_err(Failure::refused)?;
    let excluded: HashSet<String> = excluded.into_iter().collect();
    let (named, hidden): (Vec<String>, Vec<String>) = selected
        .into_iter()
        .filter(|id| !excluded.contains(id))
        .partition(|id| visible.contains(id));
    let refused = selection.tick_what_may_go(plan, &named);
    let refused = refused.into_iter().map(|(id, error)| RefusedChoice {
        id,
        reason: error.to_string(),
    });
    findings.refused_choices = hidden
        .into_iter()
        .map(refuse_hidden)
        .chain(refused)
        .collect();
    findings.selection = selection;
    note_what_stays(findings, &excluded);
    Ok(())
}

fn refuse_hidden(id: String) -> RefusedChoice {
    let reason = HIDDEN.into();
    RefusedChoice { id, reason }
}

fn note_what_stays(findings: &mut Findings, excluded: &HashSet<String>) {
    let mut reasons = findings.selection.explain_what_stays(&findings.plan);
    for item in &mut findings.plan.items {
        if let Some(reason) = reasons.remove(&item.id) {
            item.details.push((NOT_TICKED.into(), reason));
        }
        if excluded.contains(&item.id) {
            item.details.insert(0, (NOT_TICKED.into(), EXCLUDED.into()));
        }
    }
}

fn list_ids(plan: &Plan) -> HashSet<String> {
    plan.items.iter().map(|item| item.id.clone()).collect()
}
