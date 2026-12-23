use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

use super::order::split_into_waves;
use super::overlap::SelectedPlaces;
use super::recorder::Recorder;
use crate::exec::{RemovalError, remove_path};
use crate::journal::Outcome;
use crate::model::{Item, Method, Target};
use crate::platform::metadata;
use crate::safety::{Gate, Refusal};
use crate::scan::Walker;

pub const ITEMS_AT_ONCE: usize = 8;

pub fn remove_path_items(items: &[&Item], gate: &Gate, walker: &Walker, recorder: &Recorder) {
    let waves = split_into_waves(items);
    let ordered = waves.concat();
    let places = SelectedPlaces::locate(&ordered);
    let remove_at = |index: usize, item: &Item| match places.explain_overlap(index) {
        Some(reason) => recorder.skip(&item.id, &reason),
        None => recorder.process(item, || remove_path_item(item, gate, walker)),
    };
    let mut first_index = 0;
    for wave in &waves {
        remove_at_once(wave, &|position, item| {
            remove_at(first_index + position, item);
        });
        first_index += wave.len();
    }
}

fn remove_at_once(items: &[&Item], remove: &(impl Fn(usize, &Item) + Sync)) {
    let next_position = AtomicUsize::new(0);
    let remove_until_none_is_left = || {
        loop {
            let position = next_position.fetch_add(1, Ordering::Relaxed);
            let Some(item) = items.get(position) else {
                return;
            };
            remove(position, item);
        }
    };
    thread::scope(|scope| {
        for _ in 1..ITEMS_AT_ONCE.min(items.len()) {
            let _ = thread::Builder::new()
                .name("deepwash-remove".into())
                .spawn_scoped(scope, remove_until_none_is_left);
        }
        remove_until_none_is_left();
    });
}

fn remove_path_item(item: &Item, gate: &Gate, walker: &Walker) -> Result<u64, Outcome> {
    let skip = |refusal: Refusal| Outcome::Skipped(refusal.to_string());
    let cleared = gate.check(item).map_err(skip)?;
    let measured = gate.check_contents(&cleared, walker).map_err(skip)?;
    remove_path(cleared).map_err(explain)?;
    let bytes = measured.size.known_bytes();
    Ok(bytes.saturating_sub(measure_kept_folder(&item.target)))
}

fn measure_kept_folder(target: &Target) -> u64 {
    let Target::Path {
        path,
        method: Method::EmptyContents,
        ..
    } = target
    else {
        return 0;
    };
    let folder = metadata(path).ok();
    folder.and_then(|folder| folder.allocated).unwrap_or(0)
}

pub fn explain(error: RemovalError) -> Outcome {
    match error {
        RemovalError::Refused(refusal) => Outcome::Skipped(refusal.to_string()),
        RemovalError::NotRemoved { .. } | RemovalError::PartlyRemoved { .. } => {
            Outcome::Failed(error.to_string())
        }
    }
}
