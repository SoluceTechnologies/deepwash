use std::path::PathBuf;

use super::gone::Gone;
use super::overlap::{locate_item, locate_path};
use super::recorder::Recorder;
use super::unfinished::Unfinished;
use crate::exec::owner::{OwnerError, OwnerTools, run_owner_command};
use crate::journal::Outcome;
use crate::model::{CancelToken, Item, Size};
use crate::platform::Mounts;
use crate::safety::Gate;
use crate::sanitize::clean_text;
use crate::scan::Walker;

pub fn run_owner_items(
    items: &[&Item],
    ticked_paths: &[&Item],
    gate: &Gate,
    walker: &Walker,
    tools: &OwnerTools,
    recorder: &Recorder,
) {
    if items.is_empty() {
        return;
    }
    let places: Vec<(PathBuf, &Item)> = ticked_paths
        .iter()
        .map(|item| (locate_item(item, walker.mounts()), *item))
        .collect();
    for item in items {
        let gone_with = find_what_took_it_along(item, items, recorder);
        let reason =
            gone_with.or_else(|| find_what_stayed(item, &places, walker.mounts(), recorder));
        match reason {
            Some(reason) => recorder.skip(&item.id, &reason),
            None => recorder.process(item, || {
                run_owner_item(item, gate, walker, (tools, recorder.cancel()))
            }),
        }
    }
}

fn find_what_took_it_along(item: &Item, items: &[&Item], recorder: &Recorder) -> Option<String> {
    let mut others = items.iter();
    let other = others.find(|other| {
        other.id != item.id
            && recorder.has_removed(&other.id)
            && other.target.takes_the_application_of(&item.target)
    })?;
    let label = clean_text(other.label.as_ref());
    Some(format!("it is already gone with '{label}'"))
}

fn find_what_stayed(
    item: &Item,
    places: &[(PathBuf, &Item)],
    mounts: &Mounts,
    recorder: &Recorder,
) -> Option<String> {
    let folders: Vec<PathBuf> = item
        .target
        .list_changed_folders()
        .map(|folder| locate_path(folder, mounts))
        .collect();
    let is_changed = |place: &PathBuf| folders.iter().any(|folder| place.starts_with(folder));
    let mut inside = places.iter().filter(|(place, _)| is_changed(place));
    let (_, stayed) = inside.find(|(place, other)| {
        !recorder.has_removed(&other.id) && place.symlink_metadata().is_ok()
    })?;
    let label = clean_text(stayed.label.as_ref());
    Some(format!(
        "it may also remove '{label}', which stayed. See what is reported for that one"
    ))
}

pub fn run_owner_item(
    item: &Item,
    gate: &Gate,
    walker: &Walker,
    (tools, cancel): (&OwnerTools, &CancelToken),
) -> Result<Gone, Unfinished> {
    let cleared = gate
        .check_owner(item)
        .map_err(|refusal| Unfinished::left_whole(Outcome::Skipped(refusal.to_string())))?;
    let ran = run_owner_command(cleared, tools, walker, cancel).map_err(explain)?;
    let freed = if item.target.uninstalls() {
        estimate(item.size)
    } else {
        ran.freed
    };
    Ok(if ran.needs_a_restart {
        Gone::AfterARestart(freed)
    } else {
        Gone::ForGood(freed)
    })
}

fn estimate(size: Size) -> Size {
    match size {
        Size::Exact(bytes) if bytes > 0 => Size::Estimated(bytes),
        Size::Exact(_) | Size::AtLeast(_) | Size::Estimated(_) | Size::Unknown => size,
    }
}

pub fn explain(error: OwnerError) -> Unfinished {
    let reason = error.to_string();
    match error {
        OwnerError::WrongTarget(_)
        | OwnerError::Changed
        | OwnerError::PlaceNotTrusted(_)
        | OwnerError::NoEntryOfRoot
        | OwnerError::LeftToItsAccount
        | OwnerError::EntryLeftWhole(_)
        | OwnerError::NotAskedAgain(_)
        | OwnerError::NamesOthers(_)
        | OwnerError::NoRights { .. } => Unfinished::left_whole(Outcome::Skipped(reason)),
        #[cfg(windows)]
        OwnerError::StillInstalled { .. } => Unfinished {
            outcome: Outcome::Skipped(reason),
            freed: Size::Unknown,
        },
        #[cfg(windows)]
        OwnerError::Untouched(_) => Unfinished::left_whole(Outcome::Skipped(reason)),
        #[cfg(windows)]
        OwnerError::StillOpen { .. } => Unfinished::maybe_partly_gone(reason),
        OwnerError::NotStarted { .. } => Unfinished::left_whole(Outcome::Failed(reason)),
        OwnerError::EntryPartlyGone(_)
        | OwnerError::RemovedMore { .. }
        | OwnerError::NotCompared { .. }
        | OwnerError::StillThere(_)
        | OwnerError::Failed { .. }
        | OwnerError::Lost { .. }
        | OwnerError::TooSlow { .. } => Unfinished::maybe_partly_gone(reason),
    }
}
