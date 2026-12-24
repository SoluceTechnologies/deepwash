use std::collections::HashSet;
use std::path;
use std::slice;
use std::time::SystemTime;

use deepwash_core::model::{Filters, NOT_TICKED, Plan, Selection};
use deepwash_core::sanitize::clean_text;

use super::{Findings, RefusedChoice};
use crate::cli::ItemChoice;
use crate::exit::Failure;

const HIDDEN: &str = "it does not pass --min-size or --older-than";

pub fn choose(
    findings: &mut Findings,
    choice: &ItemChoice,
    filters: Filters,
) -> Result<(), Failure> {
    let known: HashSet<String> = list_ids(&findings.plan);
    let selected = expand(&choice.select, &known)?;
    let excluded = expand(&choice.exclude, &known)?;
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

fn expand(given: &[String], known: &HashSet<String>) -> Result<Vec<String>, Failure> {
    let mut ids = Vec::new();
    for text in given {
        match find_id(text, known) {
            Some(id) => ids.push(id),
            None => {
                for part in text.split(',') {
                    ids.push(find_id(part, known).ok_or_else(|| explain_unknown(part))?);
                }
            }
        }
    }
    Ok(ids)
}

fn find_id(text: &str, known: &HashSet<String>) -> Option<String> {
    let without_end = text.trim_end_matches(path::is_separator);
    let mut spellings = [text, without_end].into_iter();
    let found = spellings.find(|spelling| known.contains(*spelling))?;
    Some(found.to_string())
}

fn explain_unknown(id: &str) -> Failure {
    let id = clean_text(id.as_ref());
    Failure::usage(format!(
        "no item has the identifier '{id}'. Run the same command without --select, --exclude and --apply to see the items, then give the full path of one"
    ))
}
