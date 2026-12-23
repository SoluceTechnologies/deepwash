use std::collections::HashSet;
use std::sync::Arc;

use super::{Gate, GateError, Guard};
use crate::config::Loaded;
use crate::model::{Item, Plan, State, Target, Tool};
use crate::platform::Dirs;

struct AskedOnlyBeforeRemoval;

impl Guard for AskedOnlyBeforeRemoval {
    fn still_ok(&self, _item: &Item) -> Result<(), String> {
        Ok(())
    }
}

pub fn mark_refused_items(plan: &mut Plan, dirs: &Dirs, loaded: &Loaded) -> Result<(), GateError> {
    mark_items_refused_by(Gate::new(dirs, loaded)?, plan);
    Ok(())
}

pub(super) fn mark_items_refused_by(gate: Gate, plan: &mut Plan) {
    let tools: HashSet<Tool> = plan.items.iter().map(|item| item.tool).collect();
    let gate = tools.into_iter().fold(gate, |gate, tool| {
        gate.with_guard(tool, Arc::new(AskedOnlyBeforeRemoval))
    });
    for item in &mut plan.items {
        if item.state != State::Available || !matches!(item.target, Target::Path { .. }) {
            continue;
        }
        if let Err(refusal) = gate.check(item) {
            item.state = State::Protected(refusal.to_string());
        }
    }
}
