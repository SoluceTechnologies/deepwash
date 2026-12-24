use std::mem;

use super::{Item, ScanEvent};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Plan {
    pub items: Vec<Item>,
    pub hidden: Vec<Item>,
    pub notes: Vec<String>,
}

impl Plan {
    pub fn hide_items(&mut self, is_hidden: impl Fn(&Item) -> bool) {
        let (hidden, shown) = mem::take(&mut self.items)
            .into_iter()
            .partition(|item| is_hidden(item));
        self.items = shown;
        self.hidden.extend(hidden);
    }

    pub fn record(&mut self, event: ScanEvent) {
        match event {
            ScanEvent::Item(item) => self.items.push(item),
            ScanEvent::Note(note) => self.notes.push(note),
            ScanEvent::Progress { .. } => {}
            ScanEvent::Sized {
                id,
                size,
                last_used,
                preselected,
                added_details,
            } => {
                let mut latest_first = self.items.iter_mut().rev();
                if let Some(item) = latest_first.find(|item| item.id == id) {
                    item.size = size;
                    item.last_used = last_used;
                    item.preselected = preselected;
                    item.details.extend(added_details);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
