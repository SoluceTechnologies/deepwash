use std::collections::{HashMap, HashSet};
use std::path::Path;

use super::SelectionError;
use super::containment::Containment;
use super::exclusion::Exclusions;
use super::lookup::ItemIndex;
use super::refusal::explain_refusal;
use super::tickable::select_tickable;
use crate::model::{Item, Plan, Risk, Size, Target, add_sizes};
use crate::sanitize::clean_text;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Selection {
    pub(super) ticked_targets: HashMap<String, Target>,
    excluded_targets: HashMap<String, Target>,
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

    pub fn toggle(&mut self, plan: &Plan, id: &str) -> Result<bool, SelectionError> {
        let item = ItemIndex::read(&plan.items).find(id)?;
        let mut requested_ids = self.collect_ticked_ids(plan);
        let should_tick = !requested_ids.remove(id);
        if should_tick {
            requested_ids.insert(id);
        }
        let ticked_targets = self.select_what_may_go(plan, &requested_ids);
        if should_tick && !ticked_targets.contains_key(id) {
            let exclusions = Exclusions::read(&self.excluded_targets);
            return Err(explain_refusal(plan, item, &ticked_targets, &exclusions));
        }
        self.ticked_targets = ticked_targets;
        Ok(should_tick)
    }

    pub fn select_all(&mut self, plan: &Plan) {
        let mut requested_ids = self.collect_ticked_ids(plan);
        requested_ids.extend(
            plan.items
                .iter()
                .filter(|item| item.risk != Risk::Data)
                .map(|item| item.id.as_str()),
        );
        self.ticked_targets = self.select_what_may_go(plan, &requested_ids);
    }

    pub fn clear(&mut self) {
        self.ticked_targets.clear();
    }

    pub fn apply_flags(
        &mut self,
        plan: &Plan,
        select: &[String],
        exclude: &[String],
    ) -> Result<(), SelectionError> {
        let index = ItemIndex::read(&plan.items);
        let named_items = select.iter().map(|id| index.find(id));
        let named_items = named_items.collect::<Result<Vec<_>, _>>()?;
        let mut excluded_targets = self.excluded_targets.clone();
        let index = ItemIndex::read(plan.items.iter().chain(&plan.hidden));
        for id in exclude {
            excluded_targets.insert(id.clone(), index.find(id)?.target.clone());
        }
        let mut requested_ids = self.collect_ticked_ids(plan);
        requested_ids.extend(select.iter().map(String::as_str));
        let exclusions = Exclusions::read(&excluded_targets);
        let ticked_targets = select_tickable(plan, &requested_ids, &exclusions);
        let is_refused =
            |item: &&Item| !exclusions.cover(item) && !ticked_targets.contains_key(&item.id);
        if let Some(refused) = named_items.into_iter().find(is_refused) {
            return Err(explain_refusal(plan, refused, &ticked_targets, &exclusions));
        }
        self.ticked_targets = ticked_targets;
        self.excluded_targets = excluded_targets;
        Ok(())
    }

    pub fn holds(&self, item: &Item) -> bool {
        self.ticked_targets.get(&item.id) == Some(&item.target)
    }

    pub(crate) fn iterate_ticked_ids(&self) -> impl Iterator<Item = &str> {
        self.ticked_targets.keys().map(String::as_str)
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
        let held_back = containment.list_holders_of_unticked(&self.ticked_targets);
        let held_back = held_back.filter(|(holder, _)| !exclusions.cover(holder));
        let explain = |(holder, held): (&Item, &Item)| {
            let held = clean_text(held.id.as_ref());
            let reason = format!("removing it would also remove '{held}', which is not ticked");
            (holder.id.clone(), reason)
        };
        let explain_cover = |item: &Item| {
            let outer = clean_text(exclusions.find_folder_around(item)?.as_ref());
            let reason = format!("it is inside '{outer}', which is excluded");
            Some((item.id.clone(), reason))
        };
        let covered = plan.items.iter().filter_map(explain_cover);
        held_back.map(explain).chain(covered).collect()
    }

    pub fn has_data(&self, plan: &Plan) -> bool {
        self.iterate_ticked_items(plan)
            .any(|item| item.risk == Risk::Data)
    }

    fn select_what_may_go(
        &self,
        plan: &Plan,
        requested_ids: &HashSet<&str>,
    ) -> HashMap<String, Target> {
        let exclusions = Exclusions::read(&self.excluded_targets);
        select_tickable(plan, requested_ids, &exclusions)
    }

    fn collect_ticked_ids<'a>(&self, plan: &'a Plan) -> HashSet<&'a str> {
        self.iterate_ticked_items(plan)
            .map(|item| item.id.as_str())
            .collect()
    }

    fn iterate_ticked_items<'a>(&self, plan: &'a Plan) -> impl Iterator<Item = &'a Item> {
        plan.items.iter().filter(|item| self.holds(item))
    }
}
