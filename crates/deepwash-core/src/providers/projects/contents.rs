use std::ffi::{OsStr, OsString};
use std::path::Path;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::SystemTime;

use super::candidate::Candidate;
use super::first_name::FirstName;
use super::install_records::is_near;
use super::unnamed_packages::UnnamedPackages;
use super::version_control::name_system_with_history;
use crate::model::CancelToken;
use crate::platform::{Kind, Mounts, metadata};
use crate::scan::{Measured, Sight, Walker};

const PACKAGE_STORES: [&str; 3] = [".pnpm", ".store", ".bun"];

pub struct Contents {
    pub measured: Measured,
    pub repository_inside: Option<&'static str>,
    pub installation: Installation,
    pub unnamed_package: Option<OsString>,
    pub set_aside_by_pnpm: Option<OsString>,
    pub not_made_by_its_tools: Option<OsString>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Installation {
    NotApplicable,
    NoRecord,
    Untouched,
    ChangedSince,
}

pub fn read_contents(candidate: &Candidate, walker: &Walker, cancel: &CancelToken) -> Contents {
    let installed_at = find_installation_time(candidate, walker.mounts());
    let repository_inside = OnceLock::new();
    let not_made_by_its_tools = FirstName::default();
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
            if let Some(system) = name_system_with_history(&entry.name) {
                let _ = repository_inside.set(system);
            }
            if folder == candidate.path && !is_made_by_its_tools(candidate, &entry.name) {
                not_made_by_its_tools.keep_if_first(entry.name.clone());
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
        repository_inside: repository_inside.into_inner(),
        installation,
        unnamed_package: unnamed_packages.take_unnamed(),
        set_aside_by_pnpm: unnamed_packages.take_set_aside(),
        not_made_by_its_tools: not_made_by_its_tools.take(),
    }
}

fn is_made_by_its_tools(candidate: &Candidate, name: &OsStr) -> bool {
    let known = candidate.rule.made_by_its_tools;
    known.is_empty() || is_kept_by_tools(name) || known.iter().any(|known| name == *known)
}

fn find_installation_time(candidate: &Candidate, mounts: &Mounts) -> Option<SystemTime> {
    let folder = match &candidate.workspace {
        Some(workspace) => workspace.folder.join(candidate.path.file_name()?),
        None => candidate.path.clone(),
    };
    let records = candidate.rule.install_records.iter();
    records
        .map(|name| folder.join(name))
        .filter(|record| is_near(record, &folder, mounts))
        .filter_map(|record| metadata(&record).ok())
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
