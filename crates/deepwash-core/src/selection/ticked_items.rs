use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

use super::SelectionError;
use super::containment::Containment;
use super::exclusion::{Exclusions, find_excluded_application};
use super::lookup::ItemIndex;
use super::refusal::Refusals;
use super::staying::StaysInside;
use super::tickable::select_tickable;
use crate::model::{Item, Plan, Risk, Size, Target, add_sizes};
use crate::sanitize::clean_text;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Selection {
    pub(super) ticked_targets: HashMap<String, Target>,
    pub(super) excluded_targets: BTreeMap<String, Target>,
}

impl Selection {
    pub fn preselected(plan: &Plan) -> Self {
        let requested_ids = plan
            .items
            .iter()
            .filter(|item| item.preselected && item.risk != Risk::Data)
            .map(|item| item.id.as_str())
            .collect();
        let mut selection = Self::default();
        selection.ticked_targets = selection.select_what_may_go(plan, &requested_ids);
        selection
    }

    pub fn apply_flags(
        &mut self,
        plan: &Plan,
        select: &[String],
        exclude: &[String],
    ) -> Result<(), SelectionError> {
        let mut changed = self.clone();
        changed.exclude(plan, exclude)?;
        let refused = changed.tick_what_may_go(plan, select);
        if let Some((_, error)) = refused.into_iter().next() {
            return Err(error);
        }
        *self = changed;
        Ok(())
    }

    pub fn tick_what_may_go(
        &mut self,
        plan: &Plan,
        named_ids: &[String],
    ) -> Vec<(String, SelectionError)> {
        let mut requested_ids = self.collect_ticked_ids(plan);
        requested_ids.extend(named_ids.iter().map(String::as_str));
        let exclusions = Exclusions::read(&self.excluded_targets);
        let ticked_targets = select_tickable(plan, &requested_ids, &exclusions);
        let refusals = Refusals::read(plan, &ticked_targets, &exclusions);
        let explain = |id: &String| Some((id.clone(), refusals.explain_name(id)?));
        let refused = named_ids.iter().filter_map(explain).collect();
        self.ticked_targets = ticked_targets;
        refused
    }

    fn exclude(&mut self, plan: &Plan, ids: &[String]) -> Result<(), SelectionError> {
        let index = ItemIndex::read(plan.items.iter().chain(&plan.hidden));
        for id in ids {
            let target = index.find(id)?.target.clone();
            self.excluded_targets.insert(id.clone(), target);
        }
        Ok(())
    }

    #[must_use]
    pub fn keep_only(&self, plan: &Plan) -> Self {
        let kept = self.iterate_ticked_items(plan);
        Self {
            ticked_targets: kept
                .map(|item| (item.id.clone(), item.target.clone()))
                .collect(),
            excluded_targets: self.excluded_targets.clone(),
        }
    }

    pub fn holds(&self, item: &Item) -> bool {
        self.ticked_targets.get(&item.id) == Some(&item.target)
    }

    pub fn excludes(&self, item: &Item) -> bool {
        self.excluded_targets.contains_key(&item.id)
    }

    pub fn has_exclusions(&self) -> bool {
        !self.excluded_targets.is_empty()
    }

    pub(crate) fn iterate_ticked_ids(&self) -> impl Iterator<Item = &str> {
        self.ticked_targets.keys().map(String::as_str)
    }

    pub(crate) fn find_excluded_application_of(&self, item: &Item) -> Option<&str> {
        find_excluded_application(&item.target, &self.excluded_targets)
    }

    pub(crate) fn iterate_excluded_paths(&self) -> impl Iterator<Item = (&str, &Path)> {
        let targets = self.excluded_targets.iter();
        targets.filter_map(|(id, target)| Some((id.as_str(), target.find_path()?)))
    }

    pub fn total(&self, plan: &Plan) -> Size {
        let ticked: Vec<&Item> = self.iterate_ticked_items(plan).collect();
        add_sizes(&ticked)
    }

    pub fn explain_what_stays(&self, plan: &Plan) -> HashMap<String, String> {
        let exclusions = Exclusions::read(&self.excluded_targets);
        let containment = Containment::read(plan);
        let held_back = containment.list_holders_of_what_stays(&self.ticked_targets);
        let held_back = held_back.filter(|(holder, _)| !exclusions.cover(holder));
        let explain =
            |(holder, staying): (&Item, StaysInside)| (holder.id.clone(), staying.explain());
        let explain_exclusion = |item: &Item| {
            let reason = if let Some(outer) = exclusions.find_folder_around(item) {
                let outer = clean_text(outer.as_ref());
                format!("it is inside '{outer}', which is excluded")
            } else if let Some(inner) = exclusions
                .find_application_that_goes_too(item)
                .or_else(|| exclusions.find_folder_inside(item))
            {
                let inner = clean_text(inner.as_ref());
                format!("removing it would also remove '{inner}', which is excluded")
            } else {
                let changed = exclusions.find_folder_changed_too(item)?;
                let changed = clean_text(changed.as_ref());
                format!("it also changes '{changed}', which is excluded")
            };
            Some((item.id.clone(), reason))
        };
        let not_named = plan.items.iter().filter(|item| !exclusions.name(item));
        let excluded = not_named.filter_map(explain_exclusion);
        held_back.map(explain).chain(excluded).collect()
    }

    pub fn has_data(&self, plan: &Plan) -> bool {
        self.iterate_ticked_items(plan)
            .any(|item| item.risk == Risk::Data)
    }

    pub(super) fn select_what_may_go(
        &self,
        plan: &Plan,
        requested_ids: &HashSet<&str>,
    ) -> HashMap<String, Target> {
        let exclusions = Exclusions::read(&self.excluded_targets);
        select_tickable(plan, requested_ids, &exclusions)
    }

    pub(super) fn collect_ticked_ids<'a>(&self, plan: &'a Plan) -> HashSet<&'a str> {
        self.iterate_ticked_items(plan)
            .map(|item| item.id.as_str())
            .collect()
    }

    fn iterate_ticked_items<'a>(&self, plan: &'a Plan) -> impl Iterator<Item = &'a Item> {
        plan.items.iter().filter(|item| self.holds(item))
    }
}
