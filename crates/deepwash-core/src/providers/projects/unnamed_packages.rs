use std::ffi::OsString;
use std::path::Path;
use std::sync::Mutex;

use super::candidate::Candidate;
use super::contents::is_kept_by_tools;
use super::workspace::Workspace;
use crate::platform::{DirEntryMeta, Kind};
use crate::scan::locking::lock;

const SCOPE_MARK: &[u8] = b"@";

pub struct UnnamedPackages<'a> {
    packages: &'a Path,
    records: Option<(&'a Workspace, String)>,
    first: Mutex<Option<OsString>>,
}

impl<'a> UnnamedPackages<'a> {
    pub fn search_in(candidate: &'a Candidate) -> Self {
        let workspace = candidate.workspace.as_deref();
        Self {
            packages: &candidate.path,
            records: workspace
                .and_then(|workspace| Some((workspace, workspace.find_folder_of(candidate)?))),
            first: Mutex::default(),
        }
    }

    pub fn look_at(&self, folder: &Path, entry: &DirEntryMeta) {
        let Some((workspace, member)) = &self.records else {
            return;
        };
        let Some(package) = self.read_package_name(folder, entry) else {
            return;
        };
        let is_named = package
            .to_str()
            .is_some_and(|name| workspace.names(member, name, entry.meta.kind));
        if !is_named {
            let mut first = lock(&self.first);
            if first.as_ref().is_none_or(|first| package < *first) {
                *first = Some(package);
            }
        }
    }

    pub fn take_first(&self) -> Option<OsString> {
        lock(&self.first).take()
    }

    fn read_package_name(&self, folder: &Path, entry: &DirEntryMeta) -> Option<OsString> {
        let starts_as_scope = |name: &[u8]| name.starts_with(SCOPE_MARK);
        if folder == self.packages {
            let is_scope =
                entry.meta.kind == Kind::Dir && starts_as_scope(entry.name.as_encoded_bytes());
            let is_package = !is_scope && !is_kept_by_tools(&entry.name);
            return is_package.then(|| entry.name.clone());
        }
        if folder.parent() != Some(self.packages) {
            return None;
        }
        let scope = folder.file_name()?;
        starts_as_scope(scope.as_encoded_bytes()).then(|| {
            let mut package = scope.to_os_string();
            package.push("/");
            package.push(&entry.name);
            package
        })
    }
}
