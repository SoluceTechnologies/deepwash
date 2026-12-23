use std::time::Duration;

use super::order::order_engine_items;
use super::recorder::Recorder;
use crate::exec::engine::{EngineOps, ObjectError, remove_object};
use crate::journal::Outcome;
use crate::model::{DockerKind, Item, Target};
use crate::safety::{Gate, LiveState};

const SECONDS_PER_DAY: u64 = 86_400;

pub struct EngineAccess<'run> {
    pub engine: Option<&'run dyn EngineOps>,
    pub cache_days: u32,
}

pub fn remove_engine_items(
    items: &[&Item],
    gate: &Gate,
    access: &EngineAccess,
    recorder: &Recorder,
) {
    for item in order_engine_items(items) {
        recorder.process(item, || remove_engine_item(item, gate, access));
    }
}

fn remove_engine_item(item: &Item, gate: &Gate, access: &EngineAccess) -> Result<u64, Outcome> {
    let engine = access.engine.ok_or_else(|| {
        let reason = "no container engine is connected. Start it, then scan again";
        Outcome::Failed(reason.to_string())
    })?;
    let live = read_live_state(engine, &item.target)?;
    let cleared = gate
        .check_engine(item, &live)
        .map_err(|refusal| Outcome::Skipped(refusal.to_string()))?;
    let cache_unused_for = Duration::from_secs(u64::from(access.cache_days) * SECONDS_PER_DAY);
    let freed_bytes = remove_object(engine, cleared, cache_unused_for).map_err(explain)?;
    Ok(freed_bytes.unwrap_or_else(|| item.size.known_bytes()))
}

fn read_live_state(engine: &dyn EngineOps, target: &Target) -> Result<LiveState, Outcome> {
    match target {
        Target::Docker {
            kind: DockerKind::Container,
            id,
            ..
        } => engine
            .container_state(id)
            .map_err(|error| Outcome::Failed(error.to_string())),
        _ => Ok(LiveState::NotApplicable),
    }
}

fn explain(error: ObjectError) -> Outcome {
    match error {
        ObjectError::Refused(refusal) => Outcome::Skipped(refusal.to_string()),
        ObjectError::NotRemoved(_) | ObjectError::PartlyRemoved { .. } => {
            Outcome::Failed(error.to_string())
        }
    }
}
