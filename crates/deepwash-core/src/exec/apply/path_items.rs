use std::path::PathBuf;

use super::gone::Gone;
use super::order::split_into_waves;
use super::overlap::SelectedPlaces;
use super::recorder::Recorder;
use super::unfinished::Unfinished;
use crate::exec::{RemovalError, Trash, TrashError, remove_path};
use crate::journal::Outcome;
use crate::model::{Item, Method, Target};
use crate::parallel::share_between_threads;
use crate::safety::{Gate, Refusal};
use crate::scan::Walker;

pub const ITEMS_AT_ONCE: usize = 8;
const THREAD_NAME: &str = "deepwash-remove";

pub fn remove_path_items(
    items: &[&Item],
    gate: &Gate,
    walker: &Walker,
    trash: &Trash,
    recorder: &Recorder,
) {
    let waves = split_into_waves(items);
    let ordered = waves.concat();
    let places = SelectedPlaces::locate(&ordered, walker.mounts());
    let remove_at = |index: usize, item: &Item| match places.explain_overlap(index) {
        Some(reason) => recorder.skip(&item.id, &reason),
        None => {
            let mut arrived = None;
            recorder.process(item, || {
                remove_path_item(item, gate, walker, trash, &mut arrived)
            });
            if let Some(place) = arrived {
                recorder.look_again(item, || gate.look_where_it_arrived(item, &place));
            }
        }
    };
    let mut first_index = 0;
    for wave in &waves {
        share_between_threads(wave, ITEMS_AT_ONCE, THREAD_NAME, &|position, item| {
            remove_at(first_index + position, item);
        });
        first_index += wave.len();
    }
}

fn remove_path_item(
    item: &Item,
    gate: &Gate,
    walker: &Walker,
    trash: &Trash,
    arrived: &mut Option<PathBuf>,
) -> Result<Gone, Unfinished> {
    let skip = |refusal: Refusal| Unfinished::left_whole(Outcome::Skipped(refusal.to_string()));
    let cleared = gate.check(item).map_err(skip)?;
    let measured = gate.check_contents(&cleared, walker).map_err(skip)?;
    if goes_to_the_trash(item) {
        *arrived = Some(trash.take(&cleared).map_err(explain_trash)?);
        return Ok(Gone::ToTheTrash(measured.size));
    }
    remove_path(cleared).map_err(explain)?;
    Ok(Gone::ForGood(measured.size))
}

pub fn goes_to_the_trash(item: &Item) -> bool {
    matches!(
        item.target,
        Target::Path {
            method: Method::Trash,
            ..
        }
    )
}

pub fn explain_trash(error: TrashError) -> Unfinished {
    let reason = error.to_string();
    match error {
        TrashError::Refused(_) | TrashError::NotAccepted { .. } => {
            Unfinished::left_whole(Outcome::Skipped(reason))
        }
        #[cfg(unix)]
        TrashError::OtherFilesystem { .. } => Unfinished::left_whole(Outcome::Skipped(reason)),
        #[cfg(unix)]
        TrashError::NotMoved { .. } => Unfinished::left_whole(Outcome::Failed(reason)),
        #[cfg(unix)]
        TrashError::Unclear { .. } => Unfinished::maybe_partly_gone(reason),
    }
}

pub fn explain(error: RemovalError) -> Unfinished {
    let reason = error.to_string();
    match error {
        RemovalError::Refused(_) => Unfinished::left_whole(Outcome::Skipped(reason)),
        RemovalError::NotRemoved { .. } => Unfinished::left_whole(Outcome::Failed(reason)),
        RemovalError::PartlyRemoved { .. } => Unfinished::maybe_partly_gone(reason),
    }
}
