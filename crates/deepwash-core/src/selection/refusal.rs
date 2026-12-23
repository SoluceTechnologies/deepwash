use std::collections::HashSet;

use super::SelectionError;
use super::lookup::find_item;
use crate::model::{Item, Plan, State};
use crate::sanitize::clean_text;

pub(super) fn explain_refusal(
    plan: &Plan,
    item: &Item,
    ticked_ids: &HashSet<String>,
) -> SelectionError {
    let label = clean_text(item.label.as_ref());
    if let State::Protected(reason) | State::Skipped(reason) = &item.state {
        let reason = clean_text(reason.as_ref());
        return SelectionError::Unavailable { label, reason };
    }
    let blockers = item
        .blocked_by
        .iter()
        .filter(|id| !ticked_ids.contains(*id))
        .map(|id| {
            let name = find_item(plan, id).map_or(id, |blocker| &blocker.label);
            clean_text(name.as_ref())
        })
        .collect();
    SelectionError::Blocked { label, blockers }
}
