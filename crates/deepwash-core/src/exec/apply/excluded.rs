use std::collections::HashMap;
use std::path::PathBuf;

use super::overlap::{locate_item, locate_path};
use super::unticked::SortedItems;
use crate::model::{Item, Selection};
use crate::platform::Mounts;
use crate::sanitize::clean_text;

pub fn refuse_what_is_excluded<'plan>(
    items: Vec<&'plan Item>,
    selection: &Selection,
    mounts: &Mounts,
) -> SortedItems<'plan> {
    let id_at: HashMap<PathBuf, &str> = selection
        .iterate_excluded_paths()
        .map(|(id, path)| (locate_path(path, mounts), id))
        .collect();
    let mut sorted = SortedItems {
        accepted: Vec::new(),
        refused: Vec::new(),
    };
    if !selection.has_exclusions() {
        sorted.accepted = items;
        return sorted;
    }
    for item in items {
        let goes_too = selection.find_excluded_application_of(item).map(|id| {
            let id = clean_text(id.as_ref());
            format!("it also removes '{id}', which is excluded")
        });
        match goes_too.or_else(|| explain_exclusion(item, &id_at, mounts)) {
            Some(reason) => sorted.refused.push((&item.id, reason)),
            None => sorted.accepted.push(item),
        }
    }
    sorted
}

fn explain_exclusion(
    item: &Item,
    id_at: &HashMap<PathBuf, &str>,
    mounts: &Mounts,
) -> Option<String> {
    let place = locate_item(item, mounts);
    if let Some(outer) = place.ancestors().find_map(|folder| id_at.get(folder)) {
        let outer = clean_text(outer.as_ref());
        return Some(format!("it is inside '{outer}', which is excluded"));
    }
    let also = item.target.list_folders_changed_too();
    let also: Vec<PathBuf> = also.map(|path| locate_path(path, mounts)).collect();
    let touches = |kept: &PathBuf| {
        also.iter()
            .any(|also| also.starts_with(kept) || kept.starts_with(also))
    };
    let (_, kept) = id_at.iter().find(|(place, _)| touches(place))?;
    let kept = clean_text(kept.as_ref());
    Some(format!("it also changes '{kept}', which is excluded"))
}
