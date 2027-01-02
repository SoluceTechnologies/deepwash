use std::collections::HashMap;

use super::SelectionError;
use super::containment::Containment;
use super::exclusion::Exclusions;
use super::lookup::ItemIndex;
use super::staying::StaysInside;
use crate::model::{Item, Plan, State, Target};
use crate::sanitize::clean_text;

pub(super) struct Refusals<'run> {
    index: ItemIndex<'run>,
    what_stays_inside: HashMap<&'run str, StaysInside<'run>>,
    ticked_targets: &'run HashMap<String, Target>,
    exclusions: &'run Exclusions<'run>,
}

pub(super) struct Obstacles<'run> {
    pub(super) exclusions: &'run Exclusions<'run>,
    pub(super) what_stays_inside: Option<StaysInside<'run>>,
    pub(super) unticked_blockers: Vec<&'run str>,
}

impl<'run> Refusals<'run> {
    pub(super) fn read(
        plan: &'run Plan,
        ticked_targets: &'run HashMap<String, Target>,
        exclusions: &'run Exclusions<'run>,
    ) -> Self {
        let containment = Containment::read(plan);
        let mut what_stays_inside = HashMap::new();
        for (holder, staying) in containment.list_holders_of_what_stays(ticked_targets) {
            let first = what_stays_inside.entry(holder.id.as_str());
            first.or_insert(staying);
        }
        Self {
            index: ItemIndex::read(&plan.items),
            what_stays_inside,
            ticked_targets,
            exclusions,
        }
    }

    pub(super) fn explain_name(&self, id: &str) -> Option<SelectionError> {
        match self.index.find(id) {
            Err(error) => Some(error),
            Ok(_) if self.ticked_targets.contains_key(id) => None,
            Ok(item) if self.exclusions.cover(item) => None,
            Ok(item) => Some(self.explain(item)),
        }
    }

    pub(super) fn explain(&self, item: &'run Item) -> SelectionError {
        let blockers = item.blocked_by.iter();
        let unticked = blockers.filter(|id| !self.ticked_targets.contains_key(*id));
        let name = |id: &'run String| {
            let blocker = self.index.find(id);
            blocker.map_or(id.as_str(), |blocker| &blocker.label)
        };
        let obstacles = Obstacles {
            exclusions: self.exclusions,
            what_stays_inside: self.what_stays_inside.get(item.id.as_str()).copied(),
            unticked_blockers: unticked.map(name).collect(),
        };
        obstacles.explain(item)
    }
}

impl Obstacles<'_> {
    pub(super) fn explain(self, item: &Item) -> SelectionError {
        let label = clean_text(item.label.as_ref());
        if let State::Protected(reason) | State::Skipped(reason) = &item.state {
            let reason = clean_text(reason.text.as_ref());
            return SelectionError::Unavailable { label, reason };
        }
        if self.exclusions.name(item) {
            return SelectionError::Excluded { label };
        }
        if let Some(outer) = self.exclusions.find_folder_around(item) {
            let outer = clean_text(outer.as_ref());
            return SelectionError::InsideExcluded { label, outer };
        }
        let goes_too = self.exclusions.find_application_that_goes_too(item);
        if let Some(inner) = goes_too.or_else(|| self.exclusions.find_folder_inside(item)) {
            let inner = clean_text(inner.as_ref());
            return SelectionError::HoldsExcluded { label, inner };
        }
        if let Some(inner) = self.exclusions.find_folder_changed_too(item) {
            let inner = clean_text(inner.as_ref());
            return SelectionError::ChangesExcluded { label, inner };
        }
        let waits = !self.unticked_blockers.is_empty();
        if let Some(staying) = self.what_stays_inside.filter(|_| !waits) {
            return staying.refuse(label);
        }
        let blockers = self.unticked_blockers.into_iter();
        let blockers = blockers.map(|name| clean_text(name.as_ref())).collect();
        SelectionError::Blocked { label, blockers }
    }
}
