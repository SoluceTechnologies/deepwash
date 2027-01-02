use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::file_names::holds_any;
use super::open_project::{Activity, OpenProject, ProjectEnd};
use super::pending_item::PendingItem;
use super::place::Place;
use super::rule::Rule;
use super::version_control::WorkingCopy;
use super::workspace::Workspace;
use crate::model::Risk;
use crate::platform::{DirEntryMeta, Meta};

pub struct Candidate {
    pub path: PathBuf,
    pub root: Arc<Path>,
    pub project: Arc<Path>,
    pub rule: &'static Rule,
    pub meta: Meta,
    pub workspace: Option<Arc<Workspace>>,
    pub lacks_lock_file: bool,
    pub working_copy: Option<WorkingCopy>,
    pub unread_project_file: Option<Arc<Path>>,
    project_end: Option<Arc<ProjectEnd>>,
}

impl Candidate {
    pub fn new(
        path: PathBuf,
        meta: Meta,
        rule: &'static Rule,
        listing_beside: &[DirEntryMeta],
        place: &Place,
    ) -> Self {
        let around = || path.parent().unwrap_or(&path).into();
        let mut candidate = Self {
            project: place.project.clone().unwrap_or_else(around),
            path,
            root: place.root.clone(),
            rule,
            meta,
            workspace: None,
            lacks_lock_file: false,
            working_copy: place.working_copy.clone(),
            unread_project_file: place.unread_project_file.clone(),
            project_end: place.open_project.as_deref().map(OpenProject::watch_end),
        };
        if !rule.lock_files.is_empty() {
            let was_asked = candidate.meta.was_asked();
            let workspace = place.workspace.as_ref().filter(|_| was_asked);
            candidate.workspace = workspace
                .filter(|workspace| workspace.covers(&candidate))
                .cloned();
            candidate.lacks_lock_file =
                candidate.workspace.is_none() && !holds_any(listing_beside, rule.lock_files);
        }
        candidate
    }

    pub fn announce_after_its_project(&self, item: PendingItem) {
        match &self.project_end {
            Some(end) => end.announce(item),
            None => item.announce(Activity::default(), &self.project),
        }
    }

    pub fn risk(&self) -> Risk {
        match self.rule.risk {
            Risk::Safe if self.lacks_lock_file => Risk::Costly,
            risk => risk,
        }
    }
}
