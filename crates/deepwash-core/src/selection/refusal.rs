use std::collections::HashMap;
use std::ptr;

use super::SelectionError;
use super::containment::Containment;
use super::exclusion::Exclusions;
use super::lookup::ItemIndex;
use crate::model::{Item, Plan, State, Target};
use crate::sanitize::clean_text;

pub(super) fn explain_refusal(
    plan: &Plan,
    item: &Item,
    ticked_targets: &HashMap<String, Target>,
    exclusions: &Exclusions,
) -> SelectionError {
    let label = clean_text(item.label.as_ref());
    if let State::Protected(reason) | State::Skipped(reason) = &item.state {
        let reason = clean_text(reason.as_ref());
        return SelectionError::Unavailable { label, reason };
    }
    if exclusions.name(item) {
        return SelectionError::Excluded { label };
    }
    if let Some(outer) = exclusions.find_folder_around(item) {
        let outer = clean_text(outer.as_ref());
        return SelectionError::InsideExcluded { label, outer };
    }
    let containment = Containment::read(plan);
    let mut held_back = containment.list_holders_of_unticked(ticked_targets);
    if let Some((_, held)) = held_back.find(|(holder, _)| ptr::eq(*holder, item)) {
        let inner = clean_text(held.id.as_ref());
        return SelectionError::HoldsUnticked { label, inner };
    }
    let index = ItemIndex::read(&plan.items);
    let blockers = item
        .blocked_by
        .iter()
        .filter(|id| !ticked_targets.contains_key(*id))
        .map(|id| {
            let name = index.find(id).map_or(id, |blocker| &blocker.label);
            clean_text(name.as_ref())
        })
        .collect();
    SelectionError::Blocked { label, blockers }
}
