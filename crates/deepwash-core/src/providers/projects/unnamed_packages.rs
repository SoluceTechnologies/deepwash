use std::ffi::{OsStr, OsString};
use std::path::Path;
use std::sync::Mutex;

use super::candidate::Candidate;
use super::contents::is_kept_by_tools;
use super::workspace::Workspace;
use crate::platform::{DirEntryMeta, Kind};
use crate::scan::locking::lock;

const SCOPE_MARK: &[u8] = b"@";
const SET_ASIDE_BY_PNPM: &str = ".ignored";
const START_OF_SET_ASIDE_BY_PNPM: &[u8] = b".ignored_";

pub struct UnnamedPackages<'a> {
    packages: &'a Path,
    is_checked: bool,
    records: Option<(&'a Workspace, String)>,
    unnamed: FirstName,
    set_aside: FirstName,
}

impl<'a> UnnamedPackages<'a> {
    pub fn search_in(candidate: &'a Candidate) -> Self {
        let workspace = candidate.workspace.as_deref();
        Self {
            packages: &candidate.path,
            is_checked: !candidate.rule.install_records.is_empty(),
            records: workspace
                .and_then(|workspace| Some((workspace, workspace.find_folder_of(candidate)?))),
            unnamed: FirstName::default(),
            set_aside: FirstName::default(),
        }
    }

    pub fn look_at(&self, folder: &Path, entry: &DirEntryMeta) {
        if !self.is_checked {
            return;
        }
        let Some(name) = self.read_full_name(folder, entry) else {
            return;
        };
        if is_set_aside_by_pnpm(&entry.name) {
            self.set_aside.keep_if_first(name);
        } else if !is_kept_by_tools(&name) && !self.is_named(&name, entry.meta.kind) {
            self.unnamed.keep_if_first(name);
        }
    }

    pub fn take_unnamed(&self) -> Option<OsString> {
        self.unnamed.take()
    }

    pub fn take_set_aside(&self) -> Option<OsString> {
        self.set_aside.take()
    }

    fn is_named(&self, name: &OsStr, kind: Kind) -> bool {
        self.records.as_ref().is_none_or(|(workspace, member)| {
            name.to_str()
                .is_some_and(|name| workspace.names(member, name, kind))
        })
    }

    fn read_full_name(&self, folder: &Path, entry: &DirEntryMeta) -> Option<OsString> {
        let starts_as_scope = |name: &[u8]| name.starts_with(SCOPE_MARK);
        if folder == self.packages {
            let is_scope =
                entry.meta.kind == Kind::Dir && starts_as_scope(entry.name.as_encoded_bytes());
            return (!is_scope).then(|| entry.name.clone());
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

#[derive(Default)]
struct FirstName(Mutex<Option<OsString>>);

impl FirstName {
    fn keep_if_first(&self, name: OsString) {
        let mut first = lock(&self.0);
        if first.as_ref().is_none_or(|first| name < *first) {
            *first = Some(name);
        }
    }

    fn take(&self) -> Option<OsString> {
        lock(&self.0).take()
    }
}

fn is_set_aside_by_pnpm(name: &OsStr) -> bool {
    let bytes = name.as_encoded_bytes();
    name == SET_ASIDE_BY_PNPM || bytes.starts_with(START_OF_SET_ASIDE_BY_PNPM)
}
