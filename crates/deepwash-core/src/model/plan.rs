use std::collections::HashMap;
use std::mem;

use super::{Item, Risk, ScanEvent, Weight, WhyNotTicked};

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
                added_reasons,
            } => {
                let position = self.latest_by_id.get(&id);
                let item = position.and_then(|position| plan.items.get_mut(*position));
                if let Some(item) = item.filter(|item| item.id == id) {
                    item.size = size;
                    item.last_used = last_used;
                    item.preselected = preselected;
                    let is_about_the_only_copy =
                        |reason: &WhyNotTicked| reason.weight == Weight::OnlyCopy;
                    if added_reasons.iter().any(is_about_the_only_copy) {
                        item.risk = Risk::Data;
                    }
                    item.reasons_not_ticked.extend(added_reasons);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
