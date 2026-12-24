use super::Ticks;
use crate::model::{Plan, Selection, SelectionError, State};
use crate::sanitize::clean_text;
use crate::selection::containment::Held;
use crate::selection::exclusion::Exclusions;
use crate::selection::refusal::Obstacles;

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
        let unticked_inside = links.held.iter().find(|held| !self.holds_folder(**held));
        let obstacles = Obstacles {
            exclusions: &exclusions,
            unticked_inside: unticked_inside.and_then(|held| held.find_in(plan)),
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
            && links.held.iter().all(|held| self.holds_folder(*held))
            && !exclusions.keep(item)
    }

    fn holds_blocker(&self, position: Option<usize>) -> bool {
        position.is_some_and(|position| self.holds(position))
    }

    fn holds_folder(&self, held: Held) -> bool {
        match held {
            Held::Shown(position) => self.holds(position),
            Held::Hidden(_) => false,
        }
    }
}
