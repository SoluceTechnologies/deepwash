use std::collections::HashMap;
use std::path::Path;
use std::ptr;

use crate::model::{Item, Plan, Target};

type TickedTargets = HashMap<String, Target>;

pub(super) struct Containment<'plan> {
    holders_and_held: Vec<(&'plan Item, &'plan Item)>,
}

impl<'plan> Containment<'plan> {
    pub(super) fn read(plan: &'plan Plan) -> Self {
        let mut items_at: HashMap<&Path, Vec<&Item>> = HashMap::new();
        for item in &plan.items {
            if let Some(path) = item.find_path() {
                items_at.entry(path).or_default().push(item);
            }
        }
        let mut holders_and_held = Vec::new();
        for held in plan.items.iter().chain(&plan.hidden) {
            let folders = held.find_path().into_iter().flat_map(Path::ancestors);
            for holder in folders.filter_map(|folder| items_at.get(folder)).flatten() {
                if !ptr::eq(*holder, held) {
                    holders_and_held.push((*holder, held));
                }
            }
        }
        Self { holders_and_held }
    }

    pub(super) fn list_holders_of_unticked(
        &self,
        ticked_targets: &TickedTargets,
    ) -> impl Iterator<Item = (&'plan Item, &'plan Item)> {
        let pairs = self.holders_and_held.iter().copied();
        pairs.filter(|(_, held)| ticked_targets.get(&held.id) != Some(&held.target))
    }
}
