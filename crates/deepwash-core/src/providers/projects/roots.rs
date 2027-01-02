use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::Sender;

use super::installed_software::is_inside_installed_software;
use super::place::{Batch, OpenRepository, Place};
use super::version_control::find_repository;
use crate::model::ScanEvent;
use crate::platform::{Kind, Mounts, metadata, resolve_path};
use crate::sanitize::escape_text;

pub fn prepare_roots(
    roots: &[PathBuf],
    home: &Path,
    mounts: &Arc<Mounts>,
    batches: &Sender<Batch>,
    events: &Sender<ScanEvent>,
) -> Vec<(PathBuf, Place)> {
    let mut repositories: HashMap<PathBuf, Arc<OpenRepository>> = HashMap::new();
    let mut starts = Vec::new();
    for root in roots {
        let shown = escape_text(root.as_os_str());
        let Some(real_root) = resolve_folder(root) else {
            let text =
                format!("'{shown}' is not a folder that can be read, so it was not scanned.");
            let _ = events.send(ScanEvent::Missed(text));
            continue;
        };
        if is_inside_installed_software(home, &real_root) {
            let text = format!(
                "'{shown}' is a place where no projects are searched, so it was not scanned."
            );
            let _ = events.send(ScanEvent::Note(text));
            continue;
        }
        let repository = find_repository(&real_root, mounts).map(|folder| {
            let open = || OpenRepository::new(folder.clone(), batches.clone());
            Arc::clone(repositories.entry(folder.clone()).or_insert_with(open))
        });
        let is_repository_of_the_home = repository
            .as_ref()
            .is_some_and(|repository| repository.holds(home));
        let mut place = Place::start(&real_root, repository, batches.clone(), Arc::clone(mounts));
        if is_repository_of_the_home {
            place.open_project = None;
        }
        starts.push((real_root, place));
    }
    starts
}

fn resolve_folder(root: &Path) -> Option<PathBuf> {
    let real_root = resolve_path(root).ok()?;
    let kind = metadata(&real_root).ok()?.kind;
    (kind == Kind::Dir).then_some(real_root)
}
