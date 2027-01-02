use std::collections::HashMap;

use super::Ticks;
use crate::model::{Plan, Risk, Selection, SelectionError, Target};
use crate::selection::containment::Held;
use crate::selection::exclusion::Exclusions;

impl Ticks {
    pub fn toggle(
        &mut self,
        plan: &Plan,
        selection: &mut Selection,
        position: usize,
    ) -> Result<Vec<usize>, SelectionError> {
        if self.holds(position) {
            return Ok(self.untick(plan, selection, [position]));
        }
        match self.explain_refusal(plan, selection, position) {
            Some(refusal) => Err(refusal),
            None => Ok(self.tick(plan, selection, [position])),
        }
    }

    pub fn tick_without_data(
        &mut self,
        plan: &Plan,
        selection: &mut Selection,
        positions: impl IntoIterator<Item = usize>,
    ) -> Vec<usize> {
        let is_replaceable = |position: &usize| {
            let item = plan.items.get(*position);
            item.is_some_and(|item| item.risk != Risk::Data)
        };
        let replaceable = positions.into_iter().filter(is_replaceable);
        self.tick(plan, selection, replaceable)
    }

    pub fn tick(
        &mut self,
        plan: &Plan,
        selection: &mut Selection,
        positions: impl IntoIterator<Item = usize>,
    ) -> Vec<usize> {
        let exclusions = Exclusions::read(&selection.excluded_targets);
        let mut waiting: Vec<usize> = positions.into_iter().collect();
        let mut changed = Vec::new();
        loop {
            let count_before = changed.len();
            waiting.retain(|position| {
                let is_ticked = self.holds(*position);
                if !is_ticked && self.may_go(plan, &exclusions, *position) {
                    self.note(plan, &mut selection.ticked_targets, *position, true);
                    changed.push(*position);
                }
                !self.holds(*position)
            });
            if changed.len() == count_before {
                return changed;
            }
        }
    }

    pub fn untick(
        &mut self,
        plan: &Plan,
        selection: &mut Selection,
        positions: impl IntoIterator<Item = usize>,
    ) -> Vec<usize> {
        let mut waiting: Vec<usize> = positions.into_iter().collect();
        let mut changed = Vec::new();
        while let Some(position) = waiting.pop() {
            if !self.holds(position) {
                continue;
            }
            self.note(plan, &mut selection.ticked_targets, position, false);
            changed.push(position);
            if let Some(links) = self.links.of_items.get(position) {
                waiting.extend(links.blocked.iter().chain(&links.holders));
            }
        }
        changed
    }

    pub fn exclude(
        &mut self,
        plan: &Plan,
        selection: &mut Selection,
        position: usize,
    ) -> Vec<usize> {
        let links = self.links.of_items.get(position);
        let Some((item, links)) = plan.items.get(position).zip(links) else {
            return Vec::new();
        };
        let excluded = &mut selection.excluded_targets;
        excluded.insert(item.id.clone(), item.target.clone());
        let covered = links.held.iter().filter_map(|held| match held {
            Held::Shown(position) => Some(*position),
            Held::Hidden(_) => None,
        });
        let covered: Vec<usize> = covered.chain([position]).collect();
        let exclusions = Exclusions::read(&selection.excluded_targets);
        let items = plan.items.iter().enumerate();
        let commands = items.filter(|(_, item)| {
            matches!(item.target, Target::Owner { .. }) && exclusions.keep(item)
        });
        let commands = commands.map(|(position, _)| position);
        let covered: Vec<usize> = covered.into_iter().chain(commands).collect();
        self.untick(plan, selection, covered)
    }

    pub fn adopt_exclusions(
        &mut self,
        plan: &Plan,
        selection: &mut Selection,
        earlier: &Selection,
    ) {
        if earlier.excluded_targets.is_empty() {
            return;
        }
        let adopted = earlier.excluded_targets.clone();
        selection.excluded_targets.extend(adopted);
        let exclusions = Exclusions::read(&selection.excluded_targets);
        let items = plan.items.iter().enumerate();
        let kept = items.filter(|(_, item)| exclusions.keep(item));
        let kept: Vec<usize> = kept.map(|(position, _)| position).collect();
        self.untick(plan, selection, kept);
    }

    fn note(
        &mut self,
        plan: &Plan,
        ticked_targets: &mut HashMap<String, Target>,
        position: usize,
        is_ticked: bool,
    ) {
        let mark = self.is_ticked.get_mut(position);
        let Some((mark, item)) = mark.zip(plan.items.get(position)) else {
            return;
        };
        *mark = is_ticked;
        if is_ticked {
            self.count += 1;
            ticked_targets.insert(item.id.clone(), item.target.clone());
        } else {
            self.count -= 1;
            ticked_targets.remove(&item.id);
        }
    }
}
