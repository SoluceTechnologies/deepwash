use std::path::PathBuf;

use super::gone::Gone;
use super::order::split_into_waves;
use super::overlap::SelectedPlaces;
use super::recorder::Recorder;
use super::services::StoppedServices;
use super::unfinished::Unfinished;
use crate::exec::{OwnerTools, RemovalError, Trash, TrashError, remove_path};
use crate::journal::Outcome;
use crate::model::{Item, Method, Size, Target};
use crate::parallel::share_between_threads;
use crate::safety::{Cleared, Gate, Refusal};
use crate::scan::Walker;

pub const ITEMS_AT_ONCE: usize = 8;
const THREAD_NAME: &str = "deepwash-remove";

pub struct Hands<'run> {
    pub gate: &'run Gate,
    pub walker: &'run Walker,
    pub trash: &'run Trash,
    pub tools: &'run OwnerTools,
}

pub fn remove_path_items(
    items: &[&Item],
    items_of_the_other_round: &[&Item],
    hands: &Hands,
    recorder: &Recorder,
) {
    if items.is_empty() {
        return;
    }
    let waves = split_into_waves(items);
    let ordered = [waves.concat().as_slice(), items_of_the_other_round].concat();
    let places = SelectedPlaces::locate(&ordered, hands.walker.mounts());
    let remove_at = |index: usize, item: &Item| match places.explain_overlap(index) {
        Some(reason) => recorder.skip(&item.id, &reason),
        None => {
            let mut arrived = None;
            recorder.process(item, || remove_path_item(item, hands, &mut arrived));
            if let Some(place) = arrived {
                recorder.look_again(item, || hands.gate.look_where_it_arrived(item, &place));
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
    hands: &Hands,
    arrived: &mut Option<PathBuf>,
) -> Result<Gone, Unfinished> {
    if item.stops_first.is_empty() {
        return remove_cleared(item, hands, arrived);
    }
    clear(item, hands).map(drop)?;
    let mut stopped = StoppedServices::default();
    let without_services = Item {
        stops_first: Vec::new(),
        ..item.clone()
    };
    stopped
        .stop_all(item, hands.gate, hands.walker, hands.tools)
        .and_then(|()| remove_cleared(&without_services, hands, arrived))
        .map_err(|unfinished| stopped.name_in(unfinished))
}

fn clear(item: &Item, hands: &Hands) -> Result<(Cleared, Size), Unfinished> {
    let skip = |refusal: Refusal| Unfinished::left_whole(Outcome::Skipped(refusal.to_string()));
    let cleared = hands.gate.check(item).map_err(skip)?;
    let measured = hands.gate.check_contents(&cleared, hands.walker);
    let size = measured.map_err(skip)?.size;
    Ok((cleared, size))
}

fn remove_cleared(
    item: &Item,
    hands: &Hands,
    arrived: &mut Option<PathBuf>,
) -> Result<Gone, Unfinished> {
    let (cleared, size) = clear(item, hands)?;
    if goes_to_the_trash(item) {
        *arrived = Some(hands.trash.take(&cleared).map_err(explain_trash)?);
        return Ok(Gone::ToTheTrash(size));
    }
    remove_path(cleared).map_err(explain)?;
    Ok(Gone::ForGood(size))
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
        #[cfg(target_os = "macos")]
        TrashError::NeedsPermission { .. } => Unfinished::left_whole(Outcome::Skipped(reason)),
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
