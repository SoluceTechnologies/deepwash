use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use super::candidate::Candidate;
use super::objection::Objection;
use super::place::Destination;
use super::project_files::is_project;
use super::version_control::{find_working_copy, is_repository};
use crate::model::CancelToken;
use crate::platform::{DirEntryMeta, Kind};
use crate::scan::locking::lock;
use crate::scan::{NextFolders, Walker};

pub const BARE_REPOSITORY_FOLDERS: [&str; 2] = ["objects", "refs"];
pub const BARE_REPOSITORY_FILE: &str = "HEAD";
const NOT_READ_ENTIRELY: &str = "its contents were not read entirely";

pub struct OpenCache {
    folder: Option<Candidate>,
    around: Destination,
    found_inside: Mutex<Vec<(Candidate, Destination)>>,
    folders_only_checked: Mutex<HashSet<PathBuf>>,
    holds_work: AtomicBool,
}

impl OpenCache {
    pub fn new(folder: Candidate, around: Destination) -> Arc<Self> {
        Arc::new(Self {
            folder: Some(folder),
            around,
            found_inside: Mutex::default(),
            folders_only_checked: Mutex::default(),
            holds_work: AtomicBool::new(false),
        })
    }

    pub fn keep(&self) {
        self.holds_work.store(true, Ordering::Relaxed);
        if let Some(cache) = &self.around.cache {
            cache.keep();
        }
    }

    pub fn is_kept(&self) -> bool {
        self.holds_work.load(Ordering::Relaxed)
    }

    pub fn add(&self, candidate: Candidate, destination: Destination) {
        lock(&self.found_inside).push((candidate, destination));
    }

    pub fn check_only(&self, folder: PathBuf) {
        lock(&self.folders_only_checked).insert(folder);
    }

    pub fn is_only_checked(&self, folder: &Path) -> bool {
        lock(&self.folders_only_checked).contains(folder)
    }
}

impl Drop for OpenCache {
    fn drop(&mut self) {
        if !self.is_kept() {
            if let Some(folder) = self.folder.take() {
                self.around.receive(folder);
            }
            return;
        }
        for (candidate, mut destination) in lock(&self.found_inside).drain(..) {
            destination.cache.clone_from(&self.around.cache);
            destination.receive(candidate);
        }
    }
}

pub fn holds_work(folder: &Path, listing: &[DirEntryMeta]) -> bool {
    is_project(listing)
        || is_repository(listing)
        || find_working_copy(folder, listing).is_some()
        || is_bare_repository(listing)
}

pub fn refuse_work_at_any_depth(
    folder: &Path,
    walker: &Walker,
    cancel: &CancelToken,
) -> Result<(), Objection> {
    let has_found_work = AtomicBool::new(false);
    let discovery = walker.discover(
        vec![(folder.to_path_buf(), ())],
        cancel,
        &|folder, listing, ()| {
            if holds_work(folder, listing) {
                has_found_work.store(true, Ordering::Relaxed);
            }
            let subfolders = listing.iter().filter(|entry| entry.meta.kind == Kind::Dir);
            NextFolders {
                names: if has_found_work.load(Ordering::Relaxed) {
                    Vec::new()
                } else {
                    subfolders.map(|entry| entry.name.clone()).collect()
                },
                context: (),
            }
        },
    );
    if has_found_work.into_inner() {
        return Err(Objection::Work);
    }
    if !discovery.unreadable_folders.is_empty() || cancel.is_cancelled() {
        return Err(Objection::Unreadable(NOT_READ_ENTIRELY.to_string()));
    }
    Ok(())
}

pub fn is_bare_repository(listing: &[DirEntryMeta]) -> bool {
    let holds = |name: &str, kind: Kind| {
        let mut entries = listing.iter();
        entries
            .any(|entry| entry.name == name && (entry.meta.kind == kind || !entry.meta.was_asked()))
    };
    holds(BARE_REPOSITORY_FILE, Kind::File)
        && BARE_REPOSITORY_FOLDERS
            .iter()
            .all(|name| holds(name, Kind::Dir))
}
