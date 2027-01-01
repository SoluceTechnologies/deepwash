use super::Ticks;
use crate::model::{Item, Plan, Selection, SelectionError, State};
use crate::sanitize::clean_text;
use crate::selection::containment::Held;
use crate::selection::exclusion::Exclusions;
use crate::selection::refusal::Obstacles;
use crate::selection::staying::StaysInside;

impl Ticks {
    pub fn explain_refusal(
        &self,
        plan: &Plan,
        selection: &Selection,
        position: usize,
    ) -> Option<SelectionError> {
        let item = plan.items.get(position)?;
        let links = self.links.of_items.get(position)?;
        let exclusions = Exclusions::read(&selection.excluded_targets);
        if self.holds(position) || self.may_go(plan, &exclusions, position) {
            return None;
        }
        if links.shares_its_id {
            let id = clean_text(item.id.as_ref());
            return Some(SelectionError::SharedId { id });
        }
        let blockers = item.blocked_by.iter().zip(&links.blockers);
        let unticked = blockers.filter(|(_, blocker)| !self.holds_blocker(**blocker));
        let names = unticked.map(|(id, blocker)| {
            let blocker = blocker.and_then(|blocker| plan.items.get(blocker));
            blocker.map_or(id.as_str(), |blocker| &blocker.label)
        });
        let mut held = links.held.iter();
        let obstacles = Obstacles {
            exclusions: &exclusions,
            what_stays_inside: held.find_map(|held| self.find_what_stays(plan, item, *held)),
            unticked_blockers: names.collect(),
        };
        Some(obstacles.explain(item))
    }

    pub(super) fn may_go(&self, plan: &Plan, exclusions: &Exclusions, position: usize) -> bool {
        let links = self.links.of_items.get(position);
        let Some((item, links)) = plan.items.get(position).zip(links) else {
            return false;
        };
        item.state == State::Available
            && !links.shares_its_id
            && links.blockers.iter().all(|link| self.holds_blocker(*link))
            && !links
                .held
                .iter()
                .any(|held| self.find_what_stays(plan, item, *held).is_some())
            && !exclusions.keep(item)
    }

    fn holds_blocker(&self, position: Option<usize>) -> bool {
        position.is_some_and(|position| self.holds(position))
    }

    fn find_what_stays<'plan>(
        &self,
        plan: &'plan Plan,
        holder: &Item,
        held: Held,
    ) -> Option<StaysInside<'plan>> {
        let is_ticked = match held {
            Held::Shown(position) => self.holds(position),
            Held::Hidden(_) => false,
        };
        StaysInside::find(holder, held.find_in(plan)?, is_ticked)
    }
}
