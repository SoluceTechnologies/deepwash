use std::ffi::{OsStr, OsString};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::SystemTime;

use super::candidate::Candidate;
use super::place::REPOSITORY_MARK;
use super::unnamed_packages::UnnamedPackages;
use crate::model::CancelToken;
use crate::platform::{Kind, metadata};
use crate::scan::{Measured, Sight, Walker};

const PACKAGE_STORES: [&str; 3] = [".pnpm", ".store", ".bun"];

pub struct Contents {
    pub measured: Measured,
    pub holds_repository: bool,
    pub installation: Installation,
    pub unnamed_package: Option<OsString>,
    pub set_aside_by_pnpm: Option<OsString>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Installation {
    NotApplicable,
    NoRecord,
    Untouched,
    ChangedSince,
}

pub fn read_contents(candidate: &Candidate, walker: &Walker, cancel: &CancelToken) -> Contents {
    let installed_at = find_installation_time(candidate);
    let holds_repository = AtomicBool::new(false);
    let changed_since_installation = AtomicBool::new(false);
    let unnamed_packages = UnnamedPackages::search_in(candidate);
    let mut measured = walker.inspect(
        &candidate.path,
        walker.mounts(),
        cancel,
        &|folder, sight| {
            let Sight::Entry(entry) = sight else {
                return;
            };
            if entry.name == REPOSITORY_MARK {
                holds_repository.store(true, Ordering::Relaxed);
            }
            unnamed_packages.look_at(folder, entry);
            let is_newer = entry.meta.kind == Kind::File
                && installed_at.is_some_and(|installed_at| entry.meta.modified > installed_at);
            if is_newer && is_installed_content(&candidate.path, &folder.join(&entry.name)) {
                changed_since_installation.store(true, Ordering::Relaxed);
            }
        },
    );
    measured.newest = measured.newest.or(installed_at);
    let installation = if candidate.rule.install_records.is_empty() {
        Installation::NotApplicable
    } else if installed_at.is_none() {
        Installation::NoRecord
    } else if changed_since_installation.into_inner() {
        Installation::ChangedSince
    } else {
        Installation::Untouched
    };
    Contents {
        measured,
        holds_repository: holds_repository.into_inner(),
        installation,
        unnamed_package: unnamed_packages.take_unnamed(),
        set_aside_by_pnpm: unnamed_packages.take_set_aside(),
    }
}

fn find_installation_time(candidate: &Candidate) -> Option<SystemTime> {
    let folder = match &candidate.workspace {
        Some(workspace) => workspace.folder.join(candidate.path.file_name()?),
        None => candidate.path.clone(),
    };
    let records = candidate.rule.install_records.iter();
    records
        .filter_map(|name| metadata(&folder.join(name)).ok())
        .filter(|record| record.kind == Kind::File)
        .map(|record| record.modified)
        .max()
}

fn is_installed_content(packages: &Path, file: &Path) -> bool {
    let Ok(inside) = file.strip_prefix(packages) else {
        return true;
    };
    let mut steps = inside.iter();
    let Some(first) = steps.next() else {
        return true;
    };
    if PACKAGE_STORES.iter().any(|store| first == *store) {
        return steps.count() > 1;
    }
    !is_kept_by_tools(first)
}

pub fn is_kept_by_tools(name: &OsStr) -> bool {
    name.as_encoded_bytes().starts_with(b".")
}
