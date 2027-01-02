use std::collections::HashSet;
use std::path::Path;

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
        let wave = choose_next_wave(&waiting);
        let chosen: HashSet<&str> = wave.iter().map(|item| item.id.as_str()).collect();
        waiting.retain(|item| !chosen.contains(item.id.as_str()));
        waves.push(wave);
    }
    waves
}

fn choose_next_wave<'plan>(waiting: &[&'plan Item]) -> Vec<&'plan Item> {
    let unblocked = list_unblocked(waiting);
    if unblocked.is_empty() {
        return waiting.to_vec();
    }
    let ready = leave_out_folders_above(&unblocked, waiting);
    if ready.is_empty() {
        return leave_out_folders_above(&unblocked, &unblocked);
    }
    ready
}

fn list_unblocked<'plan>(waiting: &[&'plan Item]) -> Vec<&'plan Item> {
    let waiting_ids: HashSet<&str> = waiting.iter().map(|item| item.id.as_str()).collect();
    let is_blocked = |item: &Item| {
        let mut blockers = item.blocked_by.iter();
        blockers.any(|id| waiting_ids.contains(id.as_str()))
    };
    let unblocked = waiting.iter().filter(|item| !is_blocked(item));
    unblocked.copied().collect()
}

fn leave_out_folders_above<'plan>(items: &[&'plan Item], waiting: &[&Item]) -> Vec<&'plan Item> {
    let folders_with_items_below: HashSet<&Path> = waiting
        .iter()
        .filter_map(|item| find_parent(item))
        .flat_map(|parent| parent.ancestors().skip(1))
        .collect();
    let must_wait = |item: &Item| {
        find_parent(item).is_some_and(|parent| folders_with_items_below.contains(parent))
    };
    let ready = items.iter().filter(|item| !must_wait(item));
    ready.copied().collect()
}

fn find_parent(item: &Item) -> Option<&Path> {
    match &item.target {
        Target::Path { path, .. } => path.parent(),
        Target::Docker { .. } | Target::Owner { .. } | Target::Report { .. } => None,
    }
}

fn read_kind(item: &Item) -> Option<DockerKind> {
    match item.target {
        Target::Docker { kind, .. } => Some(kind),
        Target::Path { .. } | Target::Owner { .. } | Target::Report { .. } => None,
    }
}
