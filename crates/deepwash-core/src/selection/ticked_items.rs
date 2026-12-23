use std::collections::HashSet;
use std::ops::Add;

use super::SelectionError;
use super::lookup::find_item;
use super::refusal::explain_refusal;
use super::tickable::select_tickable;
use crate::model::{Item, Plan, Risk, Size};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Selection {
    pub(super) ticked_ids: HashSet<String>,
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
            ticked_ids: select_tickable(plan, &requested_ids),
        }
    }

    pub fn toggle(&mut self, plan: &Plan, id: &str) -> Result<bool, SelectionError> {
        let item = find_item(plan, id)?;
        let mut requested_ids = self.collect_ticked_ids();
        let should_tick = !requested_ids.remove(id);
        if should_tick {
            requested_ids.insert(id);
        }
        let ticked_ids = select_tickable(plan, &requested_ids);
        if should_tick && !ticked_ids.contains(id) {
            return Err(explain_refusal(plan, item, &ticked_ids));
        }
        self.ticked_ids = ticked_ids;
        Ok(should_tick)
    }

    pub fn select_all(&mut self, plan: &Plan) {
        let mut requested_ids = self.collect_ticked_ids();
        requested_ids.extend(
            plan.items
                .iter()
                .filter(|item| item.risk != Risk::Data)
                .map(|item| item.id.as_str()),
        );
        self.ticked_ids = select_tickable(plan, &requested_ids);
    }

    pub fn clear(&mut self) {
        self.ticked_ids.clear();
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
        let mut requested_ids = self.collect_ticked_ids();
        requested_ids.extend(select.iter().map(String::as_str));
        for id in exclude {
            requested_ids.remove(id.as_str());
        }
        let ticked_ids = select_tickable(plan, &requested_ids);
        let mut named_ids = select.iter().filter(|id| !exclude.contains(id));
        if let Some(refused_id) = named_ids.find(|id| !ticked_ids.contains(*id)) {
            let refused_item = find_item(plan, refused_id)?;
            return Err(explain_refusal(plan, refused_item, &ticked_ids));
        }
        self.ticked_ids = ticked_ids;
        Ok(())
    }

    pub fn contains(&self, id: &str) -> bool {
        self.ticked_ids.contains(id)
    }

    pub fn total(&self, plan: &Plan) -> Size {
        self.iterate_ticked_items(plan)
            .map(|item| item.size)
            .reduce(Size::add)
            .unwrap_or(Size::Exact(0))
    }

    pub fn has_data(&self, plan: &Plan) -> bool {
        self.iterate_ticked_items(plan)
            .any(|item| item.risk == Risk::Data)
    }

    fn collect_ticked_ids(&self) -> HashSet<&str> {
        self.ticked_ids.iter().map(String::as_str).collect()
    }

    fn iterate_ticked_items<'a>(&self, plan: &'a Plan) -> impl Iterator<Item = &'a Item> {
        plan.items.iter().filter(|item| self.contains(&item.id))
    }
}
