use std::collections::HashMap;

use crate::model::Plan;
use crate::selection::containment::{Containment, Held};
use crate::selection::lookup::collect_shared_ids;

#[derive(Debug, Clone, Default)]
pub(super) struct Links {
    position_by_id: HashMap<String, usize>,
    pub(super) of_items: Vec<ItemLinks>,
}

#[derive(Debug, Clone, Default)]
pub(super) struct ItemLinks {
    pub(super) shares_its_id: bool,
    pub(super) held: Vec<Held>,
    pub(super) holders: Vec<usize>,
    pub(super) blockers: Vec<Option<usize>>,
    pub(super) blocked: Vec<usize>,
}

impl Links {
    pub(super) fn read(plan: &Plan) -> Self {
        let shared_ids = collect_shared_ids(plan);
        let mut position_by_id = HashMap::with_capacity(plan.items.len());
        let mut of_items = Vec::with_capacity(plan.items.len());
        for (position, item) in plan.items.iter().enumerate() {
            let shares_its_id = shared_ids.contains(item.id.as_str());
            if !shares_its_id {
                position_by_id.insert(item.id.clone(), position);
            }
            of_items.push(ItemLinks {
                shares_its_id,
                ..ItemLinks::default()
            });
        }
        let mut links = Self {
            position_by_id,
            of_items,
        };
        links.link_blockers(plan);
        links.link_folders(plan);
        links
    }

    pub(super) fn find(&self, id: &str) -> Option<usize> {
        self.position_by_id.get(id).copied()
    }

    fn link_blockers(&mut self, plan: &Plan) {
        for (position, item) in plan.items.iter().enumerate() {
            for id in &item.blocked_by {
                let blocker = self.find(id);
                self.of_items[position].blockers.push(blocker);
                if let Some(blocker) = blocker {
                    self.of_items[blocker].blocked.push(position);
                }
            }
        }
    }

    fn link_folders(&mut self, plan: &Plan) {
        for (holder, held) in Containment::read(plan).iterate_pairs() {
            self.of_items[holder].held.push(held);
            if let Held::Shown(position) = held {
                self.of_items[position].holders.push(holder);
            }
        }
    }
}
