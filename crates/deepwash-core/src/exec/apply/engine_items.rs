use super::order::order_engine_items;
use super::recorder::Recorder;
use crate::exec::engine::{EngineOps, ObjectError, remove_object};
use crate::journal::Outcome;
use crate::model::{DockerKind, Item, Size, Target};
use crate::safety::{Gate, LiveState};
use crate::sanitize::clean_text;

pub fn remove_engine_items(
    items: &[&Item],
    gate: &Gate,
    engine: Option<&dyn EngineOps>,
    recorder: &Recorder,
) {
    for item in order_engine_items(items) {
        recorder.process(item, || remove_engine_item(item, gate, engine));
    }
}

fn remove_engine_item(
    item: &Item,
    gate: &Gate,
    engine: Option<&dyn EngineOps>,
) -> Result<Size, Outcome> {
    let engine = engine.ok_or_else(|| {
        let reason = "no container engine is connected. Start it, then scan again";
        Outcome::Failed(reason.to_string())
    })?;
    check_same_engine(engine, &item.target)?;
    let live = read_live_state(engine, &item.target)?;
    let cleared = gate
        .check_engine(item, &live)
        .map_err(|refusal| Outcome::Skipped(refusal.to_string()))?;
    let shown_size = match cleared.force_permit() {
        Some(_) => item.size.as_estimate(),
        None => item.size,
    };
    let freed = remove_object(engine, cleared).map_err(explain)?;
    Ok(freed.unwrap_or(shown_size))
}

fn check_same_engine(connected: &dyn EngineOps, target: &Target) -> Result<(), Outcome> {
    match target {
        Target::Docker { engine, .. } if engine != connected.address() => {
            Err(Outcome::Skipped(format!(
                "it belongs to the container engine at '{}', and the connected one is at '{}'. Connect to its own engine, then scan again",
                clean_text(engine.as_ref()),
                clean_text(connected.address().as_ref())
            )))
        }
        _ => Ok(()),
    }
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
