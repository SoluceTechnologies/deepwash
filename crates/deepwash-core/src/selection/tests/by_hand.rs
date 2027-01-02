use crate::model::{Plan, Risk, Selection, SelectionError};
use crate::selection::exclusion::Exclusions;
use crate::selection::lookup::ItemIndex;
use crate::selection::refusal::Refusals;

impl Selection {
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
            return Err(Refusals::read(plan, &ticked_targets, &exclusions).explain(item));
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
}
