use std::sync::Arc;

use super::choice::Choice;
use super::engine_items::remove_engine_items;
use super::excluded::refuse_what_is_excluded;
use super::filling_trash::refuse_to_empty_a_trash_that_fills;
use super::free_space::TouchedVolumes;
use super::held_items::make_holders_wait;
use super::owner_items::run_owner_items;
use super::path_items::{Hands, remove_path_items};
use super::recorder::Recorder;
use super::rounds::Rounds;
use super::unticked::refuse_holders_of_what_stays;
use super::{ApplyContext, ApplyError, ApplyEvent, Report};
use crate::exec::Trash;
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
    let trash = Trash::of_this_account(context.dirs);
    apply_through(&gate, &trash, plan, selection, context)
}

pub(super) fn apply_through(
    gate: &Gate,
    trash: &Trash,
    plan: &Plan,
    selection: &Selection,
    context: ApplyContext,
) -> Result<Report, ApplyError> {
    let mounts = gate.load_mounts().map_err(ApplyError::UnknownMounts)?;
    let walker = Walker::new(context.loaded.config.threads, mounts)?;
    let choice = Choice::read(plan, selection);
    let (folder_items, engine_items): (Vec<&Item>, Vec<&Item>) = choice
        .accepted
        .into_iter()
        .partition(|item| !matches!(item.target, Target::Docker { .. }));
    let ticked_paths: Vec<&Item> = folder_items
        .iter()
        .copied()
        .filter(|item| is_path(item))
        .collect();
    let not_excluded = refuse_what_is_excluded(folder_items, selection, walker.mounts());
    let allowed = refuse_to_empty_a_trash_that_fills(not_excluded.accepted, trash, walker.mounts());
    let folder_items =
        refuse_holders_of_what_stays(allowed.accepted, plan, selection, walker.mounts());
    let volumes = TouchedVolumes::observe(&folder_items.accepted);
    let (path_items, owner_items): (Vec<&Item>, Vec<&Item>) = folder_items
        .accepted
        .iter()
        .copied()
        .partition(|item| is_path(item));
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
    let refused = not_excluded.refused.iter().chain(&allowed.refused);
    for (id, reason) in refused.chain(&folder_items.refused) {
        recorder.skip(id, reason);
    }
    let waiting = make_holders_wait(&path_items, walker.mounts());
    let path_items: Vec<&Item> = path_items
        .iter()
        .map(|item| waiting.get(&item.id).unwrap_or(item))
        .collect();
    let rounds = Rounds::split(&path_items, &owner_items);
    let (early, late) = (&rounds.before_the_commands, &rounds.after_the_commands);
    let hands = Hands {
        gate,
        walker: &walker,
        trash,
        tools: context.owner_tools,
    };
    remove_path_items(early, late, &hands, &recorder);
    run_owner_items(
        &owner_items,
        &ticked_paths,
        gate,
        &walker,
        context.owner_tools,
        &recorder,
    );
    remove_path_items(late, early, &hands, &recorder);
    remove_engine_items(
        &engine_items,
        gate,
        context.engine,
        &recorder,
        context.cancel,
    );
    Ok(recorder.conclude(volumes.measure_gain(), trash.find_place()))
}

fn is_path(item: &Item) -> bool {
    matches!(item.target, Target::Path { .. })
}
