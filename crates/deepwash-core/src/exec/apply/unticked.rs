use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use super::overlap::locate_item;
use crate::model::{Item, Plan};
use crate::sanitize::clean_text;

pub struct SortedItems<'plan> {
    pub accepted: Vec<&'plan Item>,
    pub refused: Vec<(&'plan str, String)>,
}

pub fn refuse_holders_of_unticked<'plan>(
    items: Vec<&'plan Item>,
    plan: &Plan,
) -> SortedItems<'plan> {
    let mut items_at: HashMap<PathBuf, Vec<&str>> = HashMap::new();
    for item in &items {
        items_at
            .entry(locate_item(item))
            .or_default()
            .push(&item.id);
    }
    let ticked_ids: HashSet<&str> = items.iter().map(|item| item.id.as_str()).collect();
    let shown = plan.items.iter();
    let unticked = shown
        .filter(|item| !ticked_ids.contains(item.id.as_str()))
        .chain(&plan.hidden)
        .filter(|item| item.find_path().is_some());
    let mut reasons: HashMap<&str, String> = HashMap::new();
    for held in unticked {
        let place = locate_item(held);
        let holders = place.ancestors().filter_map(|folder| items_at.get(folder));
        for holder in holders.flatten() {
            reasons.entry(holder).or_insert_with(|| {
                let id = clean_text(held.id.as_ref());
                format!("removing it would also remove '{id}', which is not ticked")
            });
        }
    }
    let mut sorted = SortedItems {
        accepted: Vec::new(),
        refused: Vec::new(),
    };
    for item in items {
        match reasons.remove(item.id.as_str()) {
            Some(reason) => sorted.refused.push((&item.id, reason)),
            None => sorted.accepted.push(item),
        }
    }
    sorted
}
