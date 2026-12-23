use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::file_names::holds_any;
use super::rule::Rule;
use crate::model::Risk;
use crate::platform::{DirEntryMeta, Meta};

pub struct Candidate {
    pub path: PathBuf,
    pub root: Arc<Path>,
    pub project: Arc<Path>,
    pub rule: &'static Rule,
    pub meta: Meta,
    pub lacks_lock_file: bool,
}

impl Candidate {
    pub fn new(
        path: PathBuf,
        meta: Meta,
        rule: &'static Rule,
        listing_beside: &[DirEntryMeta],
        root: Arc<Path>,
        project: Option<Arc<Path>>,
    ) -> Self {
        let project = project.unwrap_or_else(|| path.parent().unwrap_or(&path).into());
        Self {
            lacks_lock_file: !rule.lock_files.is_empty()
                && !holds_any(listing_beside, rule.lock_files),
            path,
            root,
            project,
            rule,
            meta,
        }
    }

    pub fn risk(&self) -> Risk {
        match self.rule.risk {
            Risk::Safe if self.lacks_lock_file => Risk::Costly,
            risk => risk,
        }
    }
}
