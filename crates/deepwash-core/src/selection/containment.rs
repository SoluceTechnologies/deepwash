use std::collections::HashMap;
use std::path::Path;

use super::staying::StaysInside;
use crate::model::{Item, Plan, Target};

type TickedTargets = HashMap<String, Target>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Held {
    Shown(usize),
    Hidden(usize),
}

pub(super) struct Containment<'plan> {
    plan: &'plan Plan,
    holders_and_held: Vec<(usize, Held)>,
}

impl<'plan> Containment<'plan> {
    pub(super) fn read(plan: &'plan Plan) -> Self {
        let mut positions_at: HashMap<&Path, Vec<usize>> = HashMap::new();
        for (position, item) in plan.items.iter().enumerate() {
            if let Some(path) = item.find_path() {
                positions_at.entry(path).or_default().push(position);
            }
        }
        let mut holders_and_held = Vec::new();
        let shown = (0..plan.items.len()).map(Held::Shown);
        for held in shown.chain((0..plan.hidden.len()).map(Held::Hidden)) {
            let path = held.find_in(plan).and_then(Item::find_path);
            let folders = path.into_iter().flat_map(Path::ancestors);
            for holder in folders.filter_map(|folder| positions_at.get(folder)) {
                let holders = holder.iter().copied();
                let others = holders.filter(|holder| Held::Shown(*holder) != held);
                holders_and_held.extend(others.map(|holder| (holder, held)));
            }
        }
        Self {
            plan,
            holders_and_held,
        }
    }

    pub(super) fn iterate_pairs(&self) -> impl Iterator<Item = (usize, Held)> {
        self.holders_and_held.iter().copied()
    }

    pub(super) fn list_holders_of_what_stays(
        &self,
        ticked_targets: &TickedTargets,
    ) -> impl Iterator<Item = (&'plan Item, StaysInside<'plan>)> {
        let pairs = self.holders_and_held.iter();
        pairs.filter_map(|(holder, held)| {
            let holder = self.plan.items.get(*holder)?;
            let held = held.find_in(self.plan)?;
            let is_ticked = ticked_targets.get(&held.id) == Some(&held.target);
            Some((holder, StaysInside::find(holder, held, is_ticked)?))
        })
    }
}

impl Held {
    pub(super) fn find_in(self, plan: &Plan) -> Option<&Item> {
        match self {
            Self::Shown(position) => plan.items.get(position),
            Self::Hidden(position) => plan.hidden.get(position),
        }
    }
}
