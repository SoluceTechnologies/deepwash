use std::io;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};

use super::candidate::Candidate;
use super::file_names::holds_any;
use super::folder_listing::list_folder;
use super::open_cache::OpenCache;
use super::open_project::OpenProject;
use super::project_files::{PYTHON_LOCKS, find_unread_project_file, is_project};
use super::version_control::{
    WorkingCopy, find_repository, find_working_copy, find_working_copy_above, is_repository,
};
use super::workspace::Workspace;
use crate::platform::{DirEntryMeta, Mounts};
use crate::scan::FolderContext;
use crate::scan::locking::lock;

pub struct Batch {
    pub repository: Option<PathBuf>,
    pub candidates: Vec<Candidate>,
}

#[derive(Clone)]
pub struct Place {
    pub root: Arc<Path>,
    pub project: Option<Arc<Path>>,
    pub open_project: Option<Arc<OpenProject>>,
    pub workspace: Option<Arc<Workspace>>,
    pub working_copy: Option<WorkingCopy>,
    pub unread_project_file: Option<Arc<Path>>,
    pub destination: Destination,
    pub is_only_checked: bool,
    mounts: Arc<Mounts>,
}

#[derive(Clone)]
pub struct Destination {
    pub repository: Option<Arc<OpenRepository>>,
    pub cache: Option<Arc<OpenCache>>,
    batches: Sender<Batch>,
}

impl Place {
    pub fn start(
        root: &Path,
        repository: Option<Arc<OpenRepository>>,
        batches: Sender<Batch>,
        mounts: Arc<Mounts>,
    ) -> Self {
        Self {
            root: root.into(),
            project: None,
            open_project: repository.as_deref().map(OpenRepository::share_project),
            workspace: None,
            working_copy: find_working_copy_above(root, &mounts),
            unread_project_file: None,
            destination: Destination {
                repository,
                cache: None,
                batches,
            },
            is_only_checked: false,
            mounts,
        }
    }

    pub fn reach(folder: &Path, root: &Path, mounts: &Arc<Mounts>) -> io::Result<Self> {
        let batches = mpsc::channel().0;
        let repository = find_repository(root, mounts)
            .map(|folder| OpenRepository::new(folder, batches.clone()));
        let mut place = Self::start(root, repository, batches, Arc::clone(mounts));
        let mut steps: Vec<&Path> = folder
            .ancestors()
            .take_while(|step| step.starts_with(root))
            .collect();
        while let Some(step) = steps.pop() {
            place = place.enter(step, &list_folder(step, mounts)?);
        }
        Ok(place)
    }

    pub fn enter(&self, folder: &Path, listing: &[DirEntryMeta]) -> Self {
        let mut place = self.clone();
        let destination = &mut place.destination;
        if is_repository(listing) && destination.find_repository() != Some(folder) {
            let batches = destination.batches.clone();
            let repository = OpenRepository::new(folder.to_path_buf(), batches);
            place.open_project = Some(repository.share_project());
            destination.repository = Some(repository);
            place.project = None;
            place.workspace = None;
            place.working_copy = None;
            place.unread_project_file = None;
        }
        if place.project.is_none() && is_project(listing) {
            place.project = Some(folder.into());
        }
        let may_have_output = is_project(listing) || holds_any(listing, PYTHON_LOCKS);
        if place.open_project.is_none() && may_have_output {
            place.open_project = Some(OpenProject::start(folder));
        }
        if let Some(file) = find_unread_project_file(listing) {
            place.unread_project_file = Some(folder.join(&file.name).into());
            place.note_unread_part();
        }
        place.working_copy = find_working_copy(folder, listing).or(place.working_copy);
        place.workspace = Workspace::find_at(folder, listing, &self.mounts).or(place.workspace);
        place
    }
}

impl FolderContext for Place {
    fn note_unread_part(&self) {
        if let Some(project) = &self.open_project {
            project.note_unread_part();
        }
    }
}

impl Destination {
    pub fn find_repository(&self) -> Option<&Path> {
        let repository = self.repository.as_ref();
        repository.map(|repository| repository.folder.as_path())
    }

    pub fn receive(&self, candidate: Candidate) {
        if let Some(cache) = &self.cache {
            let outside_the_cache = Self {
                cache: None,
                ..self.clone()
            };
            cache.add(candidate, outside_the_cache);
        } else if let Some(repository) = &self.repository {
            lock(&repository.candidates).push(candidate);
        } else {
            let _ = self.batches.send(Batch {
                repository: None,
                candidates: vec![candidate],
            });
        }
    }
}

pub struct OpenRepository {
    folder: PathBuf,
    candidates: Mutex<Vec<Candidate>>,
    project: Arc<OpenProject>,
    batches: Sender<Batch>,
}

impl OpenRepository {
    pub fn new(folder: PathBuf, batches: Sender<Batch>) -> Arc<Self> {
        Arc::new(Self {
            project: OpenProject::start(&folder),
            folder,
            candidates: Mutex::default(),
            batches,
        })
    }

    pub fn holds(&self, folder: &Path) -> bool {
        folder.starts_with(&self.folder)
    }

    fn share_project(&self) -> Arc<OpenProject> {
        self.project.clone()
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
