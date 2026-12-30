use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::file_names::holds_any;
use super::open_project::{Activity, FinalActivity};
use super::place::Place;
use super::rule::Rule;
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
    project_activity: Option<FinalActivity>,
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
            project_activity: place
                .open_project
                .as_ref()
                .map(|project| project.promise_activity()),
        };
        if !rule.lock_files.is_empty() {
            let workspace = place.workspace.as_ref();
            candidate.workspace = workspace
                .filter(|workspace| workspace.covers(&candidate))
                .cloned();
            candidate.lacks_lock_file =
                candidate.workspace.is_none() && !holds_any(listing_beside, rule.lock_files);
        }
        candidate
    }

    pub fn wait_for_project_activity(&self) -> Activity {
        let activity = self.project_activity.as_ref();
        activity.map_or_else(Activity::default, |activity| *activity.wait())
    }

    pub fn risk(&self) -> Risk {
        match self.rule.risk {
            Risk::Safe if self.lacks_lock_file => Risk::Costly,
            risk => risk,
        }
    }
}
