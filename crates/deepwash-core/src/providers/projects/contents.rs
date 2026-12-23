use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::SystemTime;

use super::candidate::Candidate;
use super::place::REPOSITORY_MARK;
use crate::model::CancelToken;
use crate::platform::{Kind, metadata};
use crate::scan::{Measured, Sight, Walker};

const PACKAGE_STORES: [&str; 3] = [".pnpm", ".store", ".bun"];

pub struct Contents {
    pub measured: Measured,
    pub holds_repository: bool,
    pub installation: Installation,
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
    let measured = walker.inspect(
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
            let is_newer = entry.meta.kind == Kind::File
                && installed_at.is_some_and(|installed_at| entry.meta.modified > installed_at);
            if is_newer && is_in_a_package(&candidate.path, folder) {
                changed_since_installation.store(true, Ordering::Relaxed);
            }
        },
    );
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
    }
}

fn find_installation_time(candidate: &Candidate) -> Option<SystemTime> {
    let records = candidate.rule.install_records.iter();
    records
        .filter_map(|name| metadata(&candidate.path.join(name)).ok())
        .filter(|record| record.kind == Kind::File)
        .map(|record| record.modified)
        .max()
}

fn is_in_a_package(modules: &Path, folder: &Path) -> bool {
    let Ok(inside) = folder.strip_prefix(modules) else {
        return true;
    };
    let mut steps = inside.iter();
    let Some(first) = steps.next() else {
        return false;
    };
    if PACKAGE_STORES.iter().any(|store| first == *store) {
        return steps.next().is_some();
    }
    !first.as_encoded_bytes().starts_with(b".")
}
