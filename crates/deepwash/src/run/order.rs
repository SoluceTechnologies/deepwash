use std::cmp::Reverse;
use std::collections::HashMap;

use deepwash_core::model::Item;

pub fn put_biggest_projects_first(items: &mut [Item]) {
    let mut project_bytes: HashMap<String, u64> = HashMap::new();
    for item in items.iter() {
        let total = project_bytes.entry(item.group.clone()).or_default();
        *total = total.saturating_add(item.size.known_bytes());
    }
    items.sort_by_cached_key(|item| {
        (
            Reverse(project_bytes.get(&item.group).copied()),
            item.group.clone(),
            Reverse(item.size.known_bytes()),
            item.label.clone(),
        )
    });
}
