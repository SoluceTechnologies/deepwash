use std::path::Path;
use std::sync::{Arc, OnceLock};

use super::candidate::Candidate;
use super::file_names::holds_any;
use super::install_records::InstallRecord;
use super::project_files::NODE_LOCKS;
use crate::platform::{DirEntryMeta, Kind, Mounts, metadata};

const TOP: &str = "";

#[derive(Debug)]
pub struct Workspace {
    pub folder: Arc<Path>,
    mounts: Arc<Mounts>,
    records: OnceLock<Vec<InstallRecord>>,
}

impl Workspace {
    pub fn find_at(
        folder: &Path,
        listing: &[DirEntryMeta],
        mounts: &Arc<Mounts>,
    ) -> Option<Arc<Self>> {
        holds_any(listing, NODE_LOCKS).then(|| {
            Arc::new(Self {
                folder: folder.into(),
                mounts: Arc::clone(mounts),
                records: OnceLock::new(),
            })
        })
    }

    pub fn covers(&self, candidate: &Candidate) -> bool {
        if candidate.rule.install_records.is_empty() {
            return false;
        }
        self.find_folder_of(candidate).is_some_and(|folder| {
            folder == TOP || !has_own_record(candidate) && self.knows_member(&folder)
        })
    }

    pub fn names(&self, folder: &str, package: &str, kind: Kind) -> bool {
        let records = self.read_records().iter();
        let mut concerned =
            records.filter(|record| folder != TOP || record.names_packages_at_the_top());
        concerned.all(|record| record.names(folder, package, kind))
    }

    pub fn find_folder_of(&self, candidate: &Candidate) -> Option<String> {
        let package = candidate.path.parent()?.strip_prefix(&self.folder).ok()?;
        let steps: Option<Vec<&str>> = package.iter().map(|step| step.to_str()).collect();
        Some(steps?.join("/"))
    }

    fn knows_member(&self, folder: &str) -> bool {
        let records = self.read_records();
        !records.is_empty() && records.iter().all(|record| record.knows_folder(folder))
    }

    fn read_records(&self) -> &[InstallRecord] {
        self.records.get_or_init(|| {
            InstallRecord::read_all(&self.folder.join("node_modules"), &self.mounts)
        })
    }
}

fn has_own_record(candidate: &Candidate) -> bool {
    let mut records = candidate.rule.install_records.iter();
    records.any(|record| metadata(&candidate.path.join(record)).is_ok())
}
