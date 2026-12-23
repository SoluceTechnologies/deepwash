use std::collections::HashSet;
use std::path::Path;
use std::sync::{Arc, OnceLock};

use super::candidate::Candidate;
use super::file_names::holds_any;
use super::install_records::read_installed_members;
use super::project_files::NODE_LOCKS;
use crate::platform::{DirEntryMeta, metadata};

#[derive(Debug)]
pub struct Workspace {
    pub folder: Arc<Path>,
    members: OnceLock<HashSet<String>>,
}

impl Workspace {
    pub fn find_at(folder: &Path, listing: &[DirEntryMeta]) -> Option<Arc<Self>> {
        holds_any(listing, NODE_LOCKS).then(|| {
            Arc::new(Self {
                folder: folder.into(),
                members: OnceLock::new(),
            })
        })
    }

    pub fn covers(&self, candidate: &Candidate) -> bool {
        let records = candidate.rule.install_records;
        let holds = |record: &&str| metadata(&candidate.path.join(record)).is_ok();
        if records.is_empty() || records.iter().any(holds) {
            return false;
        }
        self.find_place(candidate).is_some_and(|place| {
            let packages = self.folder.join("node_modules");
            let read_members = || read_installed_members(&packages, records);
            self.members.get_or_init(read_members).contains(&place)
        })
    }

    fn find_place(&self, candidate: &Candidate) -> Option<String> {
        let package = candidate.path.parent()?.strip_prefix(&self.folder).ok()?;
        let steps: Option<Vec<&str>> = package.iter().map(|step| step.to_str()).collect();
        Some(steps?.join("/"))
    }
}
