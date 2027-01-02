mod changes;
mod links;
mod permission;

use std::ops::Add;

use links::Links;

use super::containment::Held;
use super::ticked_items::Selection;
use crate::model::{Item, Plan, Size};

#[derive(Debug, Clone, Default)]
pub struct Ticks {
    links: Links,
    is_ticked: Vec<bool>,
    count: usize,
}

impl Ticks {
    pub fn read(plan: &Plan, selection: &Selection) -> Self {
        let items = plan.items.iter();
        let is_ticked: Vec<bool> = items.map(|item| selection.holds(item)).collect();
        Self {
            links: Links::read(plan),
            count: is_ticked.iter().filter(|is_ticked| **is_ticked).count(),
            is_ticked,
        }
    }

    pub fn find(&self, id: &str) -> Option<usize> {
        self.links.find(id)
    }

    pub fn holds(&self, position: usize) -> bool {
        self.is_ticked.get(position).copied().unwrap_or(false)
    }

    pub fn count(&self) -> usize {
        self.count
    }

    pub fn list_what_could_be_ticked<'plan>(
        &self,
        plan: &'plan Plan,
        selection: &Selection,
    ) -> Vec<&'plan Item> {
        let (mut ticks, mut selection) = (self.clone(), selection.clone());
        ticks.tick(plan, &mut selection, 0..plan.items.len());
        let items = plan.items.iter().enumerate();
        let could_be_ticked = items.filter(|(position, _)| ticks.holds(*position));
        could_be_ticked.map(|(_, item)| item).collect()
    }

    pub fn total(&self, plan: &Plan) -> Size {
        let items = plan.items.iter().enumerate();
        let counted = items
            .filter(|(position, _)| self.holds(*position) && !self.goes_with_another(*position));
        let sizes = counted.map(|(_, item)| item.size);
        sizes.reduce(Size::add).unwrap_or(Size::Exact(0))
    }

    pub fn goes_with_another(&self, position: usize) -> bool {
        let Some(links) = self.links.of_items.get(position) else {
            return false;
        };
        let is_twin = |holder: usize| links.held.contains(&Held::Shown(holder));
        let mut holders = links.holders.iter().copied();
        holders.any(|holder| self.holds(holder) && (holder < position || !is_twin(holder)))
    }
}
