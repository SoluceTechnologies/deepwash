use std::collections::HashMap;
use std::ptr;

use super::SelectionError;
use super::containment::Containment;
use super::lookup::find_item;
use crate::model::{Item, Plan, State, Target};
use crate::sanitize::clean_text;

pub(super) fn explain_refusal(
    plan: &Plan,
    item: &Item,
    ticked_targets: &HashMap<String, Target>,
) -> SelectionError {
    let label = clean_text(item.label.as_ref());
    if let State::Protected(reason) | State::Skipped(reason) = &item.state {
        let reason = clean_text(reason.as_ref());
        return SelectionError::Unavailable { label, reason };
    }
    let containment = Containment::read(plan);
    let mut held_back = containment.list_holders_of_unticked(ticked_targets);
    if let Some((_, held)) = held_back.find(|(holder, _)| ptr::eq(*holder, item)) {
        let inner = clean_text(held.id.as_ref());
        return SelectionError::HoldsUnticked { label, inner };
    }
    let blockers = item
        .blocked_by
        .iter()
        .filter(|id| !ticked_targets.contains_key(*id))
        .map(|id| {
            let name = find_item(plan, id).map_or(id, |blocker| &blocker.label);
            clean_text(name.as_ref())
        })
        .collect();
    SelectionError::Blocked { label, blockers }
}
