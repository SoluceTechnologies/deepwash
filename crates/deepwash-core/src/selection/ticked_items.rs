use std::collections::{HashMap, HashSet};

use super::SelectionError;
use super::containment::Containment;
use super::lookup::find_item;
use super::refusal::explain_refusal;
use super::tickable::select_tickable;
use crate::model::{Item, Plan, Risk, Size, Target, add_sizes};
use crate::sanitize::clean_text;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Selection {
    pub(super) ticked_targets: HashMap<String, Target>,
}

impl Selection {
    pub fn preselected(plan: &Plan) -> Self {
        let requested_ids = plan
            .items
            .iter()
            .filter(|item| item.preselected && item.risk != Risk::Data)
            .map(|item| item.id.as_str())
            .collect();
        Self {
            ticked_targets: select_tickable(plan, &requested_ids),
        }
    }

    pub fn toggle(&mut self, plan: &Plan, id: &str) -> Result<bool, SelectionError> {
        let item = find_item(plan, id)?;
        let mut requested_ids = self.collect_ticked_ids(plan);
        let should_tick = !requested_ids.remove(id);
        if should_tick {
            requested_ids.insert(id);
        }
        let ticked_targets = select_tickable(plan, &requested_ids);
        if should_tick && !ticked_targets.contains_key(id) {
            return Err(explain_refusal(plan, item, &ticked_targets));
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
        self.ticked_targets = select_tickable(plan, &requested_ids);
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
        for id in select.iter().chain(exclude) {
            find_item(plan, id)?;
        }
        let mut requested_ids = self.collect_ticked_ids(plan);
        requested_ids.extend(select.iter().map(String::as_str));
        for id in exclude {
            requested_ids.remove(id.as_str());
        }
        let ticked_targets = select_tickable(plan, &requested_ids);
        let mut named_ids = select.iter().filter(|id| !exclude.contains(id));
        if let Some(refused_id) = named_ids.find(|id| !ticked_targets.contains_key(*id)) {
            let refused_item = find_item(plan, refused_id)?;
            return Err(explain_refusal(plan, refused_item, &ticked_targets));
        }
        self.ticked_targets = ticked_targets;
        Ok(())
    }

    pub fn holds(&self, item: &Item) -> bool {
        self.ticked_targets.get(&item.id) == Some(&item.target)
    }

    pub(crate) fn iterate_ticked_ids(&self) -> impl Iterator<Item = &str> {
        self.ticked_targets.keys().map(String::as_str)
    }

    pub fn total(&self, plan: &Plan) -> Size {
        let ticked: Vec<&Item> = self.iterate_ticked_items(plan).collect();
        add_sizes(&ticked)
    }

    pub fn explain_what_stays_inside(&self, plan: &Plan) -> HashMap<String, String> {
        let containment = Containment::read(plan);
        let held_back = containment.list_holders_of_unticked(&self.ticked_targets);
        let explain = |(holder, held): (&Item, &Item)| {
            let held = clean_text(held.id.as_ref());
            let reason = format!("removing it would also remove '{held}', which is not ticked");
            (holder.id.clone(), reason)
        };
        held_back.map(explain).collect()
    }

    pub fn has_data(&self, plan: &Plan) -> bool {
        self.iterate_ticked_items(plan)
            .any(|item| item.risk == Risk::Data)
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
