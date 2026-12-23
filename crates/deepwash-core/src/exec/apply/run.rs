use std::sync::Arc;

use super::engine_items::{EngineAccess, remove_engine_items};
use super::free_space::TouchedVolumes;
use super::path_items::remove_path_items;
use super::recorder::Recorder;
use super::{ApplyContext, ApplyError, Report};
use crate::model::{Item, Plan, Selection, Target};
use crate::platform::Mounts;
use crate::safety::Gate;
use crate::scan::Walker;

pub fn apply(
    plan: &Plan,
    selection: &Selection,
    context: ApplyContext,
) -> Result<Report, ApplyError> {
    let mounts = Mounts::load().map_err(ApplyError::UnknownMounts)?;
    let gate = Gate::new(context.dirs, context.loaded, Arc::new(mounts))?;
    let gate = context.guards.iter().fold(gate, |gate, (tool, guard)| {
        gate.with_guard(*tool, Arc::clone(guard))
    });
    apply_through(&gate, plan, selection, context)
}

pub(super) fn apply_through(
    gate: &Gate,
    plan: &Plan,
    selection: &Selection,
    context: ApplyContext,
) -> Result<Report, ApplyError> {
    let settings = &context.loaded.config;
    let walker = Walker::new(settings.threads, gate.mounts())?;
    let (path_items, engine_items): (Vec<&Item>, Vec<&Item>) = plan
        .items
        .iter()
        .filter(|item| selection.contains(&item.id))
        .partition(|item| matches!(item.target, Target::Path { .. }));
    let volumes = TouchedVolumes::observe(&path_items);
    let recorder = Recorder::new(context.journal, context.cancel, context.events);
    remove_path_items(&path_items, gate, &walker, &recorder);
    let access = EngineAccess {
        engine: context.engine,
        cache_days: settings.cache_days,
    };
    remove_engine_items(&engine_items, gate, &access, &recorder);
    Ok(recorder.conclude(volumes.measure_gain()))
}
