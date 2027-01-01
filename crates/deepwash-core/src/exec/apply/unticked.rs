use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use super::overlap::{locate_item, locate_path};
use crate::model::{Item, Method, Plan, Selection, Target};
use crate::platform::Mounts;
use crate::sanitize::clean_text;

pub struct SortedItems<'plan> {
    pub accepted: Vec<&'plan Item>,
    pub refused: Vec<(&'plan str, String)>,
}

pub fn refuse_holders_of_what_stays<'plan>(
    items: Vec<&'plan Item>,
    plan: &Plan,
    selection: &Selection,
    mounts: &Mounts,
) -> SortedItems<'plan> {
    let places: Vec<PathBuf> = items.iter().map(|item| locate_item(item, mounts)).collect();
    let mut items_at: HashMap<&Path, Vec<&Item>> = HashMap::new();
    for (item, place) in items.iter().zip(&places) {
        items_at.entry(place).or_default().push(item);
    }
    let ticked_ids: HashSet<&str> = items.iter().map(|item| item.id.as_str()).collect();
    let shown = plan.items.iter();
    let unticked = shown
        .filter(|item| !ticked_ids.contains(item.id.as_str()))
        .chain(&plan.hidden)
        .filter_map(|item| Some((item.id.as_str(), item.find_path()?, "not selected")));
    let excluded = selection
        .iterate_excluded_paths()
        .map(|(id, path)| (id, path, "excluded"));
    let mut reasons = refuse_holders_of_another_method(&items, &places, &items_at);
    for (id, path, state) in excluded.chain(unticked) {
        let place = locate_path(path, mounts);
        let holders = place.ancestors().filter_map(|folder| items_at.get(folder));
        for holder in holders.flatten() {
            let reason = || explain(id, &format!("which is {state}"));
            reasons.entry(&holder.id).or_insert_with(reason);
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

fn refuse_holders_of_another_method<'plan>(
    items: &[&'plan Item],
    places: &[PathBuf],
    items_at: &HashMap<&Path, Vec<&'plan Item>>,
) -> HashMap<&'plan str, String> {
    let mut reasons = HashMap::new();
    let mut staying = Vec::new();
    for (held, place) in items.iter().zip(places) {
        for (holder, folder) in list_holders(held, place, items_at) {
            let objection = explain_objection(holder, held, folder == place);
            if let Some(objection) = objection
                && !reasons.contains_key(holder.id.as_str())
            {
                reasons.insert(holder.id.as_str(), explain(&held.id, objection));
                staying.push((holder, folder));
            }
        }
    }
    for (stays, place) in staying {
        for (holder, _) in list_holders(stays, place, items_at) {
            let reason = || explain(&stays.id, "which stays");
            reasons.entry(&holder.id).or_insert_with(reason);
        }
    }
    reasons
}

fn list_holders<'plan, 'place>(
    held: &Item,
    place: &'place Path,
    items_at: &HashMap<&Path, Vec<&'plan Item>>,
) -> Vec<(&'plan Item, &'place Path)> {
    let folders = place.ancestors().filter_map(|folder| {
        let holders = items_at.get(folder)?.iter();
        Some(holders.map(move |holder| (*holder, folder)))
    });
    let holders = folders.flatten();
    holders.filter(|(holder, _)| holder.id != held.id).collect()
}

fn explain_objection(holder: &Item, held: &Item, is_same_place: bool) -> Option<&'static str> {
    find_method(holder)?.explain_why_it_may_not_take(find_method(held)?, is_same_place)
}

fn find_method(item: &Item) -> Option<Method> {
    match item.target {
        Target::Path { method, .. } => Some(method),
        Target::Docker { .. } => None,
    }
}

fn explain(id: &str, reason: &str) -> String {
    let id = clean_text(id.as_ref());
    format!("removing it would also remove '{id}', {reason}")
}
