use std::collections::HashMap;
use std::sync::Arc;

use deepwash_core::model::{Item, Plan, Target, Ticks};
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
    label: String,
    touch: Touch,
}

#[derive(Debug, Default)]
pub struct ChoicesOfAbsentItems(HashMap<String, Choice>);

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Lost {
    pub dropped: Vec<String>,
    pub no_longer_listed: Vec<String>,
}

impl ChoicesOfAbsentItems {
    pub fn untick_all(&mut self) {
        for choice in self.0.values_mut() {
            choice.touch = Touch::Unticked;
        }
    }
}

impl Lost {
    pub fn is_empty(&self) -> bool {
        self.dropped.is_empty() && self.no_longer_listed.is_empty()
    }
}

impl Choice {
    fn read(item: &Item, touch: Touch) -> Self {
        Self {
            target: item.target.clone(),
            label: clean_text(item.label.as_ref()),
            touch,
        }
    }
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
    lost: Lost,
}

impl Carrying<'_> {
    fn choose(&mut self, position: usize, target: &Target, touch: Touch, label: &str) {
        let is_same = self
            .plan
            .items
            .get(position)
            .is_some_and(|item| item.target == *target);
        match touch {
            Touch::Never | Touch::Gone => return,
            Touch::Unticked => self.wanted.unticked.push(position),
            Touch::Ticked if is_same => self.wanted.ticked.push(position),
            Touch::Ticked => {
                self.lost.dropped.push(clean_text(label.as_ref()));
                return;
            }
        }
        if let Some(kept) = self.touches.get_mut(position) {
            *kept = touch;
        }
    }
}

impl Earlier {
    pub fn carry_over(
        self,
        scanned: &mut Scanned,
        absent: &mut ChoicesOfAbsentItems,
    ) -> (Vec<Touch>, Lost) {
        let Scanned {
            findings, ticks, ..
        } = scanned;
        let (plan, selection) = (&findings.plan, &mut findings.selection);
        ticks.adopt_exclusions(plan, selection, &self.findings.selection);
        let mut carrying = Carrying {
            plan,
            touches: vec![Touch::Never; plan.items.len()],
            wanted: Wanted::default(),
            lost: Lost::default(),
        };
        absent.0.retain(|id, choice| match ticks.find(id) {
            Some(position) => {
                carrying.choose(position, &choice.target, choice.touch, &choice.label);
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
                carrying.choose(position, &item.target, touch, &item.label);
                continue;
            }
            if self.ticks.holds(earlier) {
                let label = clean_text(item.label.as_ref());
                carrying.lost.no_longer_listed.push(label);
            }
            if touch != Touch::Never {
                absent.0.insert(item.id.clone(), Choice::read(item, touch));
            }
        }
        let Carrying {
            mut touches,
            wanted,
            mut lost,
            ..
        } = carrying;
        ticks.untick(plan, selection, wanted.unticked);
        ticks.tick(plan, selection, wanted.ticked.iter().copied());
        let refused = wanted.ticked.into_iter();
        for position in refused.filter(|position| !ticks.holds(*position)) {
            if let Some(touch) = touches.get_mut(position) {
                *touch = Touch::Never;
            }
            let label = plan.items.get(position).map(|item| item.label.as_ref());
            lost.dropped.extend(label.map(clean_text));
        }
        (touches, lost)
    }
}
