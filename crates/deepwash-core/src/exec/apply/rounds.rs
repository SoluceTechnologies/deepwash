use std::collections::{HashMap, HashSet};

use crate::model::{Item, Target};

pub struct Rounds<'plan> {
    pub before_the_commands: Vec<&'plan Item>,
    pub after_the_commands: Vec<&'plan Item>,
}

impl<'plan> Rounds<'plan> {
    pub fn split(path_items: &[&'plan Item], commands: &[&'plan Item]) -> Self {
        let selected = path_items.iter().chain(commands);
        let by_id: HashMap<&str, &Item> = selected.map(|item| (item.id.as_str(), *item)).collect();
        let waits = |item: &&Item| waits_for_a_command(item, &by_id);
        let (after_the_commands, before_the_commands) = path_items.iter().copied().partition(waits);
        Self {
            before_the_commands,
            after_the_commands,
        }
    }
}

fn waits_for_a_command(item: &Item, by_id: &HashMap<&str, &Item>) -> bool {
    let mut known = HashSet::new();
    let mut waiting = vec![item];
    while let Some(item) = waiting.pop() {
        let blockers = item.blocked_by.iter();
        for blocker in blockers.filter_map(|id| by_id.get(id.as_str()).copied()) {
            if matches!(blocker.target, Target::Owner { .. }) {
                return true;
            }
            if known.insert(blocker.id.as_str()) {
                waiting.push(blocker);
            }
        }
    }
    false
}
