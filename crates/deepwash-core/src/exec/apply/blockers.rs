use std::collections::HashSet;
use std::sync::Mutex;

use crate::model::{Item, Plan};
use crate::sanitize::clean_text;
use crate::scan::locking::lock;

pub struct Blockers<'plan> {
    plan: &'plan Plan,
    removed_ids: Mutex<HashSet<String>>,
}

impl<'plan> Blockers<'plan> {
    pub fn new(plan: &'plan Plan) -> Self {
        Self {
            plan,
            removed_ids: Mutex::default(),
        }
    }

    pub fn note_removed(&self, id: &str) {
        lock(&self.removed_ids).insert(id.to_string());
    }

    pub fn has_removed(&self, id: &str) -> bool {
        lock(&self.removed_ids).contains(id)
    }

    pub fn explain_what_blocks(&self, item: &Item) -> Option<String> {
        let removed_ids = lock(&self.removed_ids);
        let kept = item
            .blocked_by
            .iter()
            .find(|id| !removed_ids.contains(*id))?;
        let blocker = self.plan.items.iter().find(|other| other.id == *kept);
        let label = clean_text(blocker.map_or(kept, |blocker| &blocker.label).as_ref());
        Some(format!(
            "'{label}' must go first and was not removed. See what is reported for that one"
        ))
    }
}
