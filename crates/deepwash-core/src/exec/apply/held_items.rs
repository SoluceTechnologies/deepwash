use std::collections::HashMap;
use std::path::{Path, PathBuf};

use super::overlap::locate_item;
use crate::model::Item;
use crate::platform::Mounts;

pub fn make_holders_wait(path_items: &[&Item], mounts: &Mounts) -> HashMap<String, Item> {
    let is_blocked = |item: &&Item| !item.blocked_by.is_empty();
    if !path_items.iter().any(is_blocked) {
        return HashMap::new();
    }
    let located = path_items.iter().map(|item| locate_item(item, mounts));
    let places: Vec<PathBuf> = located.collect();
    let mut items_at: HashMap<&Path, Vec<&Item>> = HashMap::new();
    let mut place_of: HashMap<&str, &Path> = HashMap::new();
    for (item, place) in path_items.iter().zip(&places) {
        items_at.entry(place).or_default().push(item);
        place_of.insert(&item.id, place);
    }
    let mut waiting: HashMap<String, Item> = HashMap::new();
    for (held, place) in path_items.iter().zip(&places) {
        for folder in place.ancestors() {
            let holders = items_at.get(folder).into_iter().flatten();
            for holder in holders.filter(|holder| holder.id != held.id) {
                let goes_along = |blocker: &str| {
                    let place = place_of.get(blocker);
                    place.is_some_and(|place| place.starts_with(folder))
                };
                let blockers = held.blocked_by.iter();
                for blocker in blockers.filter(|blocker| !goes_along(blocker)) {
                    let holder = waiting
                        .entry(holder.id.clone())
                        .or_insert_with(|| (*holder).clone());
                    if !holder.blocked_by.contains(blocker) {
                        holder.blocked_by.push(blocker.clone());
                    }
                }
            }
        }
    }
    waiting
}
