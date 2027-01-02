use super::gone::Gone;
use super::live_states::LiveStates;
use super::order::order_engine_items;
use super::recorder::Recorder;
use super::unfinished::Unfinished;
use crate::exec::engine::{EngineOps, ObjectError, remove_object};
use crate::journal::Outcome;
use crate::model::{CancelToken, Item, Size, Target};
use crate::safety::Gate;
use crate::sanitize::clean_text;

pub fn remove_engine_items(
    items: &[&Item],
    gate: &Gate,
    engine: Option<&dyn EngineOps>,
    recorder: &Recorder,
    cancel: &CancelToken,
) {
    let mut live = LiveStates::default();
    for item in order_engine_items(items) {
        if let Some(engine) = engine.filter(|_| !recorder.is_held_back(item)) {
            live.prepare(engine, &item.target, cancel);
        }
        recorder.process(item, || {
            remove_engine_item(item, gate, engine, &live).map(Gone::ForGood)
        });
    }
}

fn remove_engine_item(
    item: &Item,
    gate: &Gate,
    engine: Option<&dyn EngineOps>,
    live: &LiveStates,
) -> Result<Size, Unfinished> {
    let engine = engine.ok_or_else(|| {
        let reason = "no container engine is connected. Start it, then scan again";
        Unfinished::left_whole(Outcome::Failed(reason.to_string()))
    })?;
    check_same_address(engine, &item.target).map_err(Unfinished::left_whole)?;
    live.check_same_engine(item)?;
    let live = live.read(engine, &item.target)?;
    let cleared = gate
        .check_engine(item, &live)
        .map_err(|refusal| Unfinished::left_whole(Outcome::Skipped(refusal.to_string())))?;
    let shown_size = match cleared.force_permit() {
        Some(_) => item.size.as_estimate(),
        None => item.size,
    };
    let freed = remove_object(engine, cleared).map_err(explain)?;
    Ok(freed.unwrap_or(shown_size))
}

fn check_same_address(connected: &dyn EngineOps, target: &Target) -> Result<(), Outcome> {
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

fn explain(error: ObjectError) -> Unfinished {
    let reason = error.to_string();
    match error {
        ObjectError::Refused(_) => Unfinished::left_whole(Outcome::Skipped(reason)),
        ObjectError::NotRemoved(cause) if !cause.may_have_removed_something() => {
            Unfinished::left_whole(Outcome::Failed(reason))
        }
        ObjectError::NotRemoved(_)
        | ObjectError::OnlyNamesRemoved { .. }
        | ObjectError::PartlyRemoved { .. } => Unfinished::maybe_partly_gone(reason),
    }
}
