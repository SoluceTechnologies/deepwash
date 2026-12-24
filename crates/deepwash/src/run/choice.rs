use std::collections::HashSet;
use std::slice;
use std::time::SystemTime;

use deepwash_core::model::{Filters, NOT_TICKED, Plan, Selection};

use super::names::ItemNames;
use super::{Findings, RefusedChoice};
use crate::cli::ItemChoice;
use crate::exit::Failure;

const HIDDEN: &str = "it does not pass --min-size or --older-than";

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
    findings.selection = Selection::preselected(plan);
    let (named, hidden): (Vec<String>, Vec<String>) = selected
        .into_iter()
        .filter(|id| !excluded.contains(id))
        .partition(|id| visible.contains(id));
    findings.excluded_ids = excluded;
    findings.excluded_ids.retain(|id| visible.contains(id));
    findings.refused_choices = hidden.into_iter().map(refuse_hidden).collect();
    tick(findings, named)?;
    explain_what_stays_inside(findings);
    Ok(())
}

fn refuse_hidden(id: String) -> RefusedChoice {
    let reason = HIDDEN.into();
    RefusedChoice { id, reason }
}

fn tick(findings: &mut Findings, named: Vec<String>) -> Result<(), Failure> {
    let Findings {
        plan,
        selection,
        excluded_ids,
        refused_choices,
        ..
    } = findings;
    selection
        .apply_flags(plan, &[], excluded_ids)
        .map_err(Failure::refused)?;
    if selection.apply_flags(plan, &named, excluded_ids).is_ok() {
        return Ok(());
    }
    let mut waiting = named;
    loop {
        let count_before_pass = waiting.len();
        let mut refused = Vec::new();
        for id in waiting {
            let one = slice::from_ref(&id);
            if let Err(error) = selection.apply_flags(plan, one, excluded_ids) {
                let reason = error.to_string();
                refused.push(RefusedChoice { id, reason });
            }
        }
        if refused.len() == count_before_pass {
            refused_choices.extend(refused);
            return Ok(());
        }
        waiting = refused.into_iter().map(|refused| refused.id).collect();
    }
}

fn explain_what_stays_inside(findings: &mut Findings) {
    let mut reasons = findings.selection.explain_what_stays_inside(&findings.plan);
    for item in &mut findings.plan.items {
        if let Some(reason) = reasons.remove(&item.id) {
            item.details.push((NOT_TICKED.into(), reason));
        }
    }
}

fn list_ids(plan: &Plan) -> HashSet<String> {
    plan.items.iter().map(|item| item.id.clone()).collect()
}
