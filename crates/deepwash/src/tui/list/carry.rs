use std::collections::HashMap;
use std::sync::Arc;

use deepwash_core::model::{Item, Plan, Risk, Target, Ticks};
use deepwash_core::sanitize::clean_text;

use super::Touch;
use crate::run::Findings;
use crate::tui::message::Scanned;

#[derive(Debug)]
pub struct Earlier {
    pub findings: Arc<Findings>,
    pub ticks: Ticks,
    pub touches: Vec<Touch>,
}

#[derive(Debug, Clone)]
struct Choice {
    target: Target,
    risk: Risk,
    name: String,
    touch: Touch,
}

#[derive(Debug, Default)]
pub struct ChoicesOfAbsentItems(HashMap<String, Choice>);

#[derive(Debug, Default, PartialEq, Eq)]
pub struct ChangedTicks {
    pub dropped: Vec<String>,
    pub no_longer_listed: Vec<String>,
    pub ticked_again: Vec<String>,
}

impl ChoicesOfAbsentItems {
    pub fn untick_all(&mut self) {
        for choice in self.0.values_mut() {
            choice.touch = Touch::Unticked;
        }
    }
}

impl ChangedTicks {
    pub fn is_empty(&self) -> bool {
        self.dropped.is_empty() && self.no_longer_listed.is_empty() && self.ticked_again.is_empty()
    }
}

impl Choice {
    fn read(item: &Item, touch: Touch) -> Self {
        Self {
            target: item.target.clone(),
            risk: item.risk,
            name: name_with_place(item),
            touch,
        }
    }
}

fn name_with_place(item: &Item) -> String {
    let name = match &item.target {
        Target::Path { .. } | Target::Owner { .. } | Target::Report { .. } => item.id.clone(),
        Target::Docker { .. } => format!("{} in {}", item.label, item.group),
    };
    clean_text(name.as_ref())
}

pub fn note_named_items(scanned: &Scanned) -> Vec<Touch> {
    let items = scanned.findings.plan.items.iter().enumerate();
    items
        .map(|(position, item)| {
            if scanned.ticks.holds(position) && !item.preselected {
                Touch::Ticked
            } else {
                Touch::Never
            }
        })
        .collect()
}

#[derive(Default)]
struct Wanted {
    unticked: Vec<usize>,
    ticked: Vec<usize>,
}

struct Carrying<'scan> {
    plan: &'scan Plan,
    touches: Vec<Touch>,
    wanted: Wanted,
}

impl Carrying<'_> {
    fn choose(&mut self, position: usize, target: &Target, risk: Risk, touch: Touch) -> bool {
        let item = self.plan.items.get(position);
        let is_same = item.is_some_and(|item| {
            let became_data = item.risk == Risk::Data && risk != Risk::Data;
            item.target == *target && !became_data
        });
        match touch {
            Touch::Never | Touch::Gone => return true,
            Touch::Unticked => self.wanted.unticked.push(position),
            Touch::Ticked if is_same => self.wanted.ticked.push(position),
            Touch::Ticked => return false,
        }
        if let Some(kept) = self.touches.get_mut(position) {
            *kept = touch;
        }
        true
    }
}

impl Earlier {
    pub fn carry_over(
        self,
        scanned: &mut Scanned,
        absent: &mut ChoicesOfAbsentItems,
    ) -> (Vec<Touch>, ChangedTicks) {
        let Scanned {
            findings, ticks, ..
        } = scanned;
        let (plan, selection) = (&findings.plan, &mut findings.selection);
        ticks.adopt_exclusions(plan, selection, &self.findings.selection);
        let mut carrying = Carrying {
            plan,
            touches: vec![Touch::Never; plan.items.len()],
            wanted: Wanted::default(),
        };
        let mut changed = ChangedTicks::default();
        let mut returned = Vec::new();
        absent.0.retain(|id, choice| match ticks.find(id) {
            Some(position) => {
                if !carrying.choose(position, &choice.target, choice.risk, choice.touch) {
                    changed.dropped.push(choice.name.clone());
                } else if choice.touch == Touch::Ticked {
                    returned.push(position);
                }
                false
            }
            None => true,
        });
        let items = self.findings.plan.items.iter().enumerate();
        for ((earlier, item), touch) in items.zip(self.touches) {
            if touch == Touch::Gone {
                continue;
            }
            if let Some(position) = ticks.find(&item.id) {
                if !carrying.choose(position, &item.target, item.risk, touch) {
                    changed.dropped.push(name_with_place(item));
                }
                continue;
            }
            let was_ticked = self.ticks.holds(earlier);
            if was_ticked {
                changed.no_longer_listed.push(name_with_place(item));
            }
            if was_ticked || touch != Touch::Never {
                absent.0.insert(item.id.clone(), Choice::read(item, touch));
            }
        }
        let Carrying {
            mut touches,
            wanted,
            ..
        } = carrying;
        ticks.untick(plan, selection, wanted.unticked);
        ticks.tick(plan, selection, wanted.ticked.iter().copied());
        let refused = wanted.ticked.into_iter();
        for position in refused.filter(|position| !ticks.holds(*position)) {
            if let Some(touch) = touches.get_mut(position) {
                *touch = Touch::Never;
            }
            let item = plan.items.get(position);
            changed.dropped.extend(item.map(name_with_place));
        }
        returned.retain(|position| ticks.holds(*position));
        let returned = returned.into_iter();
        let returned = returned.filter_map(|position| plan.items.get(position));
        changed.ticked_again = returned.map(name_with_place).collect();
        (touches, changed)
    }
}
