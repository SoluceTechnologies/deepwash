use super::owner_items::run_owner_item;
use super::unfinished::Unfinished;
use crate::exec::OwnerTools;
use crate::journal::Outcome;
use crate::model::{CancelToken, Item};
use crate::safety::Gate;
use crate::sanitize::clean_text;
use crate::scan::Walker;

#[derive(Default)]
pub struct StoppedServices(Vec<String>);

impl StoppedServices {
    pub fn stop_all(
        &mut self,
        item: &Item,
        gate: &Gate,
        walker: &Walker,
        tools: &OwnerTools,
    ) -> Result<(), Unfinished> {
        for service in &item.stops_first {
            let stopped = run_owner_item(service, gate, walker, (tools, &CancelToken::new()));
            stopped.map_err(|unfinished| keep_the_application(service, unfinished.outcome))?;
            self.0.push(service.label.clone());
        }
        Ok(())
    }

    pub fn name_in(&self, unfinished: Unfinished) -> Unfinished {
        if self.0.is_empty() {
            return unfinished;
        }
        let stopped = self.0.join(", ");
        let add = |reason: String| {
            format!("{reason}. Stopped before that: {stopped}. It starts again at the next login")
        };
        Unfinished {
            outcome: match unfinished.outcome {
                Outcome::Skipped(reason) => Outcome::Skipped(add(reason)),
                Outcome::Failed(reason) => Outcome::Failed(add(reason)),
                outcome => outcome,
            },
            ..unfinished
        }
    }
}

fn keep_the_application(service: &Item, outcome: Outcome) -> Unfinished {
    let label = clean_text(service.label.as_ref());
    let add = |reason: String| {
        format!("{reason}. The application stays, because this could not be stopped first: {label}")
    };
    Unfinished::left_whole(match outcome {
        Outcome::Skipped(reason) => Outcome::Skipped(add(reason)),
        Outcome::Failed(reason) => Outcome::Failed(add(reason)),
        outcome => outcome,
    })
}
