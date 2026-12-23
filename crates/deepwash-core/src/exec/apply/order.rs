use std::collections::HashSet;

use crate::model::{DockerKind, Item, Target};

pub fn order_engine_items<'plan>(items: &[&'plan Item]) -> Vec<&'plan Item> {
    let mut by_kind = items.to_vec();
    by_kind.sort_by_key(|item| read_kind(item));
    by_kind
        .chunk_by(|item, next| read_kind(item) == read_kind(next))
        .flat_map(split_into_waves)
        .flatten()
        .collect()
}

pub fn split_into_waves<'plan>(items: &[&'plan Item]) -> Vec<Vec<&'plan Item>> {
    let mut waves = Vec::new();
    let mut waiting = items.to_vec();
    while !waiting.is_empty() {
        let waiting_ids: HashSet<&str> = waiting.iter().map(|item| item.id.as_str()).collect();
        let (blocked, ready): (Vec<_>, Vec<_>) = waiting.into_iter().partition(|item| {
            let mut blockers = item.blocked_by.iter();
            blockers.any(|id| waiting_ids.contains(id.as_str()))
        });
        if ready.is_empty() {
            waves.push(blocked);
            break;
        }
        waves.push(ready);
        waiting = blocked;
    }
    waves
}

fn read_kind(item: &Item) -> Option<DockerKind> {
    match item.target {
        Target::Docker { kind, .. } => Some(kind),
        Target::Path { .. } => None,
    }
}
