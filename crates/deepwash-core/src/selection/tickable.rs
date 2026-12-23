use std::collections::HashSet;

use super::lookup::collect_shared_ids;
use crate::model::{Plan, State};

pub(super) fn select_tickable(plan: &Plan, requested_ids: &HashSet<&str>) -> HashSet<String> {
    let shared_ids = collect_shared_ids(plan);
    let mut ticked_ids = HashSet::new();
    loop {
        let count_before_pass = ticked_ids.len();
        for item in &plan.items {
            if item.state == State::Available
                && requested_ids.contains(item.id.as_str())
                && !shared_ids.contains(item.id.as_str())
                && item.blocked_by.iter().all(|id| ticked_ids.contains(id))
            {
                ticked_ids.insert(item.id.clone());
            }
        }
        if ticked_ids.len() == count_before_pass {
            return ticked_ids;
        }
    }
}
