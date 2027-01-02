use std::cmp::Reverse;
use std::collections::HashMap;

use deepwash_core::model::{DockerKind, Item};
use deepwash_core::providers::read_rule_id;
use deepwash_core::rules::Family;

use super::cache_rule::find_rule;
use super::stakes::find_kind;

pub fn put_biggest_groups_first(items: &mut [Item]) {
    let mut family_bytes: HashMap<Option<Family>, u64> = HashMap::new();
    let mut group_bytes: HashMap<(String, Option<String>), u64> = HashMap::new();
    for item in items.iter() {
        let bytes = item.size.known_bytes();
        let of_family = family_bytes.entry(find_family(item)).or_default();
        *of_family = of_family.saturating_add(bytes);
        let of_group = group_bytes.entry(name_group(item)).or_default();
        *of_group = of_group.saturating_add(bytes);
    }
    items.sort_by_cached_key(|item| {
        let (family, group) = (find_family(item), name_group(item));
        (
            family.is_none(),
            Reverse(family_bytes.get(&family).copied()),
            family,
            Reverse(group_bytes.get(&group).copied()),
            group,
            Reverse(item.size.known_bytes()),
            item.label.clone(),
        )
    });
}

fn find_family(item: &Item) -> Option<Family> {
    find_rule(item).map(|rule| rule.family)
}

fn name_group(item: &Item) -> (String, Option<String>) {
    let rule = read_rule_id(item).map(str::to_string);
    (item.group.clone(), rule)
}

pub fn put_kinds_in_order(objects: &mut [Item]) {
    objects.sort_by_cached_key(|object| {
        let kind = find_kind(object);
        let rank = (kind != Some(DockerKind::BuildCache))
            .then(|| (Reverse(object.size.known_bytes()), object.label.clone()));
        (kind, Reverse(object.group.clone()), rank)
    });
}
