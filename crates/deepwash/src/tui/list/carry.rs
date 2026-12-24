use deepwash_core::sanitize::clean_text;

use super::{Earlier, Touch};
use crate::tui::message::Scanned;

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

impl Earlier {
    pub fn carry_over(self, scanned: &mut Scanned) -> (Vec<Touch>, Vec<String>) {
        let Scanned { findings, ticks } = scanned;
        let (plan, selection) = (&findings.plan, &mut findings.selection);
        ticks.adopt_exclusions(plan, selection, &self.findings.selection);
        let mut touches = vec![Touch::Never; plan.items.len()];
        let (mut unticked, mut ticked, mut changed) = (Vec::new(), Vec::new(), Vec::new());
        for (item, touch) in self.findings.plan.items.iter().zip(self.touches) {
            let position = ticks.find(&item.id);
            let found = position.and_then(|position| Some((position, plan.items.get(position)?)));
            let Some((position, found)) = found else {
                continue;
            };
            match touch {
                Touch::Never => continue,
                Touch::Unticked => unticked.push(position),
                Touch::Ticked if found.target == item.target => ticked.push(position),
                Touch::Ticked => {
                    changed.push(clean_text(item.label.as_ref()));
                    continue;
                }
            }
            if let Some(kept) = touches.get_mut(position) {
                *kept = touch;
            }
        }
        ticks.untick(plan, selection, unticked);
        ticks.tick(plan, selection, ticked.iter().copied());
        for position in ticked
            .into_iter()
            .filter(|position| !ticks.holds(*position))
        {
            if let Some(touch) = touches.get_mut(position) {
                *touch = Touch::Never;
            }
            let label = plan.items.get(position).map(|item| item.label.as_ref());
            changed.extend(label.map(clean_text));
        }
        (touches, changed)
    }
}
