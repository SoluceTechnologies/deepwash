use std::collections::HashMap;
use std::mem;

use super::{Item, Risk, ScanEvent};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Plan {
    pub items: Vec<Item>,
    pub hidden: Vec<Item>,
    pub notes: Vec<String>,
    pub is_incomplete: bool,
}

impl Plan {
    pub fn hide_items(&mut self, is_hidden: impl Fn(&Item) -> bool) {
        let (hidden, shown) = mem::take(&mut self.items)
            .into_iter()
            .partition(|item| is_hidden(item));
        self.items = shown;
        self.hidden.extend(hidden);
    }
}

#[derive(Debug, Default)]
pub struct PlanRecorder {
    latest_by_id: HashMap<String, usize>,
}

impl PlanRecorder {
    pub fn record(&mut self, plan: &mut Plan, event: ScanEvent) {
        match event {
            ScanEvent::Item(item) => {
                let position = plan.items.len();
                self.latest_by_id.insert(item.id.clone(), position);
                plan.items.push(item);
            }
            ScanEvent::Note(note) => plan.notes.push(note),
            ScanEvent::Missed(note) => {
                plan.notes.push(note);
                plan.is_incomplete = true;
            }
            ScanEvent::Progress { .. } => {}
            ScanEvent::Sized {
                id,
                size,
                last_used,
                preselected,
                may_be_unique,
                added_details,
            } => {
                let position = self.latest_by_id.get(&id);
                let item = position.and_then(|position| plan.items.get_mut(*position));
                if let Some(item) = item.filter(|item| item.id == id) {
                    item.size = size;
                    item.last_used = last_used;
                    item.preselected = preselected;
                    if may_be_unique {
                        item.risk = Risk::Data;
                    }
                    item.details.extend(added_details);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
