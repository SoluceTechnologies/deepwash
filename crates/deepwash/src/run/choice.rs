use std::collections::HashSet;
use std::path;
use std::slice;

use deepwash_core::model::{Plan, Selection};
use deepwash_core::sanitize::clean_text;

use super::filters::Filters;
use super::{Findings, RefusedChoice};
use crate::cli::Global;
use crate::exit::Failure;

const HIDDEN: &str = "it does not pass --min-size or --older-than";

pub fn choose(findings: &mut Findings, global: &Global, filters: &Filters) -> Result<(), Failure> {
    let known: HashSet<String> = list_ids(&findings.plan);
    let selected = expand(&global.select, &known)?;
    let excluded = expand(&global.exclude, &known)?;
    let plan = &mut findings.plan;
    plan.items.retain(|item| filters.accept(item));
    let visible = list_ids(plan);
    findings.hidden_count = known.len() - visible.len();
    findings.selection = Selection::preselected(plan);
    let (named, hidden): (Vec<String>, Vec<String>) = selected
        .into_iter()
        .filter(|id| !excluded.contains(id))
        .partition(|id| visible.contains(id));
    findings.excluded_ids = excluded;
    findings.excluded_ids.retain(|id| visible.contains(id));
    tick(findings, &named)?;
    let refuse = |id| RefusedChoice {
        id,
        reason: HIDDEN.into(),
    };
    findings
        .refused_choices
        .extend(hidden.into_iter().map(refuse));
    Ok(())
}

fn tick(findings: &mut Findings, named: &[String]) -> Result<(), Failure> {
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
    if selection.apply_flags(plan, named, excluded_ids).is_ok() {
        return Ok(());
    }
    for id in named {
        let one = slice::from_ref(id);
        if let Err(error) = selection.apply_flags(plan, one, excluded_ids) {
            refused_choices.push(RefusedChoice {
                id: id.clone(),
                reason: error.to_string(),
            });
        }
    }
    Ok(())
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
