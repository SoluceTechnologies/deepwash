use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};

use super::candidate::Candidate;
use super::project_files::is_project;
use crate::platform::DirEntryMeta;
use crate::scan::locking::lock;

pub const REPOSITORY_MARK: &str = ".git";

pub struct Batch {
    pub repository: Option<PathBuf>,
    pub candidates: Vec<Candidate>,
}

#[derive(Clone)]
pub struct Place {
    pub root: Arc<Path>,
    pub project: Option<Arc<Path>>,
    pub repository: Option<Arc<OpenRepository>>,
}

impl Place {
    pub fn enter(&self, folder: &Path, listing: &[DirEntryMeta], batches: &Sender<Batch>) -> Self {
        let mut place = self.clone();
        if is_repository(listing) && !self.is_in_repository(folder) {
            place.repository = Some(OpenRepository::new(folder.to_path_buf(), batches.clone()));
            place.project = None;
        }
        if place.project.is_none() && is_project(listing) {
            place.project = Some(folder.into());
        }
        place
    }

    fn is_in_repository(&self, folder: &Path) -> bool {
        let repository = self.repository.as_ref();
        repository.is_some_and(|repository| repository.folder == folder)
    }
}

pub fn is_repository(listing: &[DirEntryMeta]) -> bool {
    listing.iter().any(|entry| entry.name == REPOSITORY_MARK)
}

pub struct OpenRepository {
    folder: PathBuf,
    candidates: Mutex<Vec<Candidate>>,
    batches: Sender<Batch>,
}

impl OpenRepository {
    pub fn new(folder: PathBuf, batches: Sender<Batch>) -> Arc<Self> {
        Arc::new(Self {
            folder,
            candidates: Mutex::default(),
            batches,
        })
    }

    pub fn add(&self, candidate: Candidate) {
        lock(&self.candidates).push(candidate);
    }
}

impl Drop for OpenRepository {
    fn drop(&mut self) {
        let candidates = std::mem::take(&mut *lock(&self.candidates));
        if !candidates.is_empty() {
            let _ = self.batches.send(Batch {
                repository: Some(std::mem::take(&mut self.folder)),
                candidates,
            });
        }
    }
}
