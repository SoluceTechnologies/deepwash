use std::path::PathBuf;
use std::sync::Arc;

use deepwash_core::model::{Risk, SelectionError, State};

use super::{ToolList, Touch};
use crate::run::{Findings, Reclaimable, list_leftovers_inside};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TickedMany {
    pub ticked: usize,
    pub despite_a_reason: usize,
    pub left_as_data: usize,
    pub left_otherwise: usize,
}

impl ToolList {
    pub fn toggle(&mut self, position: usize) -> Result<Vec<usize>, SelectionError> {
        let Findings {
            plan, selection, ..
        } = Arc::make_mut(&mut self.findings);
        let item = plan.items.get(position);
        let inside = item.map(|item| list_leftovers_inside(&plan.items, item));
        let inside = inside.filter(|inside| !inside.is_empty() && !self.ticks.holds(position));
        let changed = match inside {
            None => self.ticks.toggle(plan, selection, position)?,
            Some(inside) => {
                let wanted = inside.into_iter().chain([position]);
                let changed = self.ticks.tick(plan, selection, wanted);
                if let Some(refusal) = self.ticks.explain_refusal(plan, selection, position) {
                    self.ticks.untick(plan, selection, changed);
                    return Err(refusal);
                }
                changed
            }
        };
        self.note_touches(&changed);
        Ok(changed)
    }

    pub fn tick_what_is_shown(&mut self) -> TickedMany {
        let shown: Vec<usize> = self.view.iterate_positions().collect();
        let Findings {
            plan, selection, ..
        } = Arc::make_mut(&mut self.findings);
        let shown_items = shown.iter().copied();
        let changed = self.ticks.tick_without_data(plan, selection, shown_items);
        let left = shown
            .iter()
            .filter(|position| !self.ticks.holds(**position));
        let left = left.filter_map(|position| plan.items.get(*position));
        let left = left.filter(|item| item.state == State::Available);
        let (data, other): (Vec<_>, Vec<_>) = left.partition(|item| item.risk == Risk::Data);
        let had_a_reason = |position: &&usize| {
            let item = plan.items.get(**position);
            item.is_some_and(|item| item.list_reasons_not_ticked().next().is_some())
        };
        let result = TickedMany {
            ticked: changed.len(),
            despite_a_reason: changed
                .iter()
                .filter(|position| had_a_reason(position))
                .count(),
            left_as_data: data.len(),
            left_otherwise: other.len(),
        };
        self.note_touches(&changed);
        result
    }

    pub fn untick_what_is_shown(&mut self) -> usize {
        let shown: Vec<usize> = self.view.iterate_positions().collect();
        let Findings {
            plan, selection, ..
        } = Arc::make_mut(&mut self.findings);
        let changed = self.ticks.untick(plan, selection, shown.iter().copied());
        self.note_touches(&shown);
        self.note_touches(&changed);
        if self.view.filter.is_empty() {
            self.absent.untick_all();
        }
        changed.len()
    }

    pub fn keep(&mut self, position: usize) -> Option<(PathBuf, usize)> {
        let Findings {
            plan, selection, ..
        } = Arc::make_mut(&mut self.findings);
        let path = plan.items.get(position)?.find_path()?.to_path_buf();
        let changed = self.ticks.exclude(plan, selection, position);
        self.note_touches(&changed);
        self.could_be_freed = Reclaimable::read(&self.findings, &self.ticks);
        let others = changed.iter().filter(|other| **other != position);
        Some((path, others.count()))
    }

    fn note_touches(&mut self, changed: &[usize]) {
        for position in changed {
            let is_ticked = self.ticks.holds(*position);
            if let Some(touch) = self.touches.get_mut(*position) {
                *touch = if is_ticked {
                    Touch::Ticked
                } else {
                    Touch::Unticked
                };
            }
        }
        self.total = self.ticks.total(&self.findings.plan);
    }
}
