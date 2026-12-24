use std::collections::{HashMap, HashSet};

use super::containment::Containment;
use super::exclusion::Exclusions;
use super::lookup::collect_shared_ids;
use crate::model::{Plan, State, Target};

pub(super) fn select_tickable(
    plan: &Plan,
    requested_ids: &HashSet<&str>,
    exclusions: &Exclusions,
) -> HashMap<String, Target> {
    let containment = Containment::read(plan);
    let mut allowed_ids = requested_ids.clone();
    for item in &plan.items {
        if exclusions.cover(item) || exclusions.find_folder_inside(item).is_some() {
            allowed_ids.remove(item.id.as_str());
        }
    }
    loop {
        let ticked_targets = select_unblocked(plan, &allowed_ids);
        let count_before_pass = allowed_ids.len();
        for (holder, _) in containment.list_holders_of_unticked(&ticked_targets) {
            allowed_ids.remove(holder.id.as_str());
        }
        if allowed_ids.len() == count_before_pass {
            return ticked_targets;
        }
    }
}

fn select_unblocked(plan: &Plan, requested_ids: &HashSet<&str>) -> HashMap<String, Target> {
    let shared_ids = collect_shared_ids(plan);
    let mut ticked_targets = HashMap::new();
    loop {
        let count_before_pass = ticked_targets.len();
        for item in &plan.items {
            if item.state == State::Available
                && requested_ids.contains(item.id.as_str())
                && !shared_ids.contains(item.id.as_str())
                && item
                    .blocked_by
                    .iter()
                    .all(|id| ticked_targets.contains_key(id))
            {
                ticked_targets.insert(item.id.clone(), item.target.clone());
            }
        }
        if ticked_targets.len() == count_before_pass {
            return ticked_targets;
        }
    }
}
