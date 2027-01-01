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
    if id_at.is_empty() {
        sorted.accepted = items;
        return sorted;
    }
    for item in items {
        let place = locate_item(item, mounts);
        match place.ancestors().find_map(|folder| id_at.get(folder)) {
            Some(outer) => {
                let outer = clean_text(outer.as_ref());
                let reason = format!("it is inside '{outer}', which is excluded");
                sorted.refused.push((&item.id, reason));
            }
            None => sorted.accepted.push(item),
        }
    }
    sorted
}
