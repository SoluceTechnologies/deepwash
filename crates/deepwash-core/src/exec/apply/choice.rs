use std::collections::HashMap;

use crate::model::{Item, Plan, Selection};

pub struct Choice<'run> {
    pub accepted: Vec<&'run Item>,
    pub refused: Vec<(&'run str, &'static str)>,
}

impl<'run> Choice<'run> {
    pub fn read(plan: &'run Plan, selection: &'run Selection) -> Self {
        let mut items_by_id: HashMap<&str, Vec<&Item>> = HashMap::new();
        for item in &plan.items {
            items_by_id.entry(&item.id).or_default().push(item);
        }
        let find_problem = |id: &str| match items_by_id.get(id).map(Vec::as_slice) {
            None => Some("it is no longer in the list. Scan again"),
            Some([item]) if selection.holds(item) => None,
            Some([_]) => Some("it is not what was ticked. Scan again to see what it is now"),
            Some(_) => Some(
                "several items have the same identifier. This is a defect in Deepwash, please report it",
            ),
        };
        let mut refused: Vec<_> = selection
            .iterate_ticked_ids()
            .filter_map(|id| Some((id, find_problem(id)?)))
            .collect();
        refused.sort_unstable();
        let is_accepted =
            |item: &&Item| selection.contains(&item.id) && find_problem(&item.id).is_none();
        Self {
            accepted: plan.items.iter().filter(is_accepted).collect(),
            refused,
        }
    }
}
