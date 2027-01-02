use std::sync::Arc;

use super::choice::Choice;
use super::engine_items::remove_engine_items;
use super::excluded::refuse_what_is_excluded;
use super::free_space::TouchedVolumes;
use super::path_items::remove_path_items;
use super::recorder::Recorder;
use super::unticked::refuse_holders_of_what_stays;
use super::{ApplyContext, ApplyError, ApplyEvent, Report};
use crate::model::{Item, Plan, Selection, Target};
use crate::safety::Gate;
use crate::scan::Walker;

pub fn apply(
    plan: &Plan,
    selection: &Selection,
    context: ApplyContext,
) -> Result<Report, ApplyError> {
    let gate = Gate::new(context.dirs, context.loaded)?;
    let gate = context.guards.iter().fold(gate, |gate, (tool, guard)| {
        gate.with_guard(*tool, Arc::clone(guard))
    });
    let _ = context.events.send(ApplyEvent::GateOpened);
    apply_through(&gate, plan, selection, context)
}

pub(super) fn apply_through(
    gate: &Gate,
    plan: &Plan,
    selection: &Selection,
    context: ApplyContext,
) -> Result<Report, ApplyError> {
    let mounts = gate.load_mounts().map_err(ApplyError::UnknownMounts)?;
    let walker = Walker::new(context.loaded.config.threads, mounts)?;
    let choice = Choice::read(plan, selection);
    let (path_items, engine_items): (Vec<&Item>, Vec<&Item>) = choice
        .accepted
        .into_iter()
        .partition(|item| matches!(item.target, Target::Path { .. }));
    let not_excluded = refuse_what_is_excluded(path_items, selection, walker.mounts());
    let path_items =
        refuse_holders_of_what_stays(not_excluded.accepted, plan, selection, walker.mounts());
    let volumes = TouchedVolumes::observe(&path_items.accepted);
    let recorder = Recorder::new(
        plan,
        context.journal,
        context.goes_on_without_journal,
        context.cancel,
        context.events,
    );
    for (id, reason) in choice.refused {
        recorder.skip(id, reason);
    }
    for (id, reason) in not_excluded.refused.iter().chain(&path_items.refused) {
        recorder.skip(id, reason);
    }
    remove_path_items(&path_items.accepted, gate, &walker, &recorder);
    remove_engine_items(
        &engine_items,
        gate,
        context.engine,
        &recorder,
        context.cancel,
    );
    Ok(recorder.conclude(volumes.measure_gain()))
}
