use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use super::information::read_of_bundle;
use super::nested::{has_ending, list_bundles_inside};
use crate::applications::local_paths::{LocalPaths, NotLocal};
use crate::applications::machine::Machine;
use crate::applications::{Application, Identifier, Installed, Locked, Source};
use crate::parallel::share_between_threads;
use crate::platform::metadata;
use crate::safety::is_of_macos;
use crate::sanitize::clean_text;
use crate::scan::locking::lock;

pub(super) const FOLDER: &str = "Applications";
const ENDING: &str = "app";
const FRAMEWORK: &str = "framework";
const DEEPEST_FOLDER: usize = 8;
const BUNDLES_AT_ONCE: usize = 8;

pub(super) fn list(machine: &Machine) -> Installed {
    let mut search = Search {
        local: &machine.local,
        known: HashSet::new(),
        bundles: Vec::new(),
        installed: Installed::default(),
    };
    for place in [machine.root, machine.home] {
        search.look_in(&place.join(FOLDER), DEEPEST_FOLDER);
    }
    let mut installed = search.installed;
    installed.merge(describe_all(&machine.local, &search.bundles));
    installed
}

pub(super) fn describe_all(local: &LocalPaths, bundles: &[PathBuf]) -> Installed {
    let all = Mutex::new(Installed::default());
    share_between_threads(
        bundles,
        BUNDLES_AT_ONCE,
        "bundles",
        &|_, bundle: &PathBuf| {
            let described = describe(local, bundle);
            lock(&all).merge(described);
        },
    );
    all.into_inner().unwrap_or_else(PoisonError::into_inner)
}

struct Search<'a> {
    local: &'a LocalPaths,
    known: HashSet<PathBuf>,
    bundles: Vec<PathBuf>,
    installed: Installed,
}

impl Search<'_> {
    fn look_in(&mut self, folder: &Path, depth: usize) {
        let entries = match self.local.list_folder(folder) {
            Ok(entries) => entries,
            Err(NotLocal::Missing) => return,
            Err(problem) => return add_problem(&mut self.installed, folder, &problem.to_string()),
        };
        for entry in entries {
            let is_bundle = is_a_bundle(&entry);
            let real = match self.local.resolve(&entry) {
                Ok(real) => real,
                Err(NotLocal::Missing) if !is_bundle => continue,
                Err(problem) => {
                    add_problem(&mut self.installed, &entry, &problem.to_string());
                    continue;
                }
            };
            let is_folder = self.local.is_folder(&real).unwrap_or(false);
            if !is_folder || !self.known.insert(real.clone()) {
                continue;
            }
            if is_bundle || is_a_bundle(&real) {
                self.bundles.push(real);
            } else if depth > 1 {
                self.look_in(&real, depth - 1);
            } else {
                let why = "is too deep below other folders and was not read";
                add_problem(&mut self.installed, &real, why);
            }
        }
    }
}

fn describe(local: &LocalPaths, bundle: &Path) -> Installed {
    let mut installed = Installed::default();
    let information = match read_of_bundle(local, bundle) {
        Ok(Some(information)) => information,
        Ok(None) => {
            add_problem(&mut installed, bundle, "has no file Info.plist");
            return installed;
        }
        Err(why) => {
            add_problem(
                &mut installed,
                bundle,
                &format!("cannot be described: {why}"),
            );
            return installed;
        }
    };
    if let Some(problem) = &information.problem {
        add_problem(&mut installed, bundle, problem);
    }
    let is_mine = metadata(bundle).is_ok_and(|found| found.owner_is_me == Some(true));
    let application = Application {
        version: information.version,
        identifiers: information.identifier.into_iter().collect(),
        name_in_information: information.name,
        place: Some(bundle.to_path_buf()),
        locked: (!is_mine).then_some(Locked::OtherOwner),
        ..Application::new(Source::Bundle, write_name(bundle))
    };
    let is_of_macos = application
        .identifiers
        .iter()
        .any(|identifier| matches!(identifier, Identifier::BundleId(name) if is_of_macos(name)));
    installed.applications.push(application);
    if !is_of_macos {
        add_nested(local, bundle, &mut installed);
    }
    installed
}

fn add_nested(local: &LocalPaths, bundle: &Path, installed: &mut Installed) {
    if local.has_mount_below(bundle) {
        return add_problem(installed, bundle, "holds another disk, which was not read");
    }
    let nested = match list_bundles_inside(bundle) {
        Ok(nested) => nested,
        Err(error) => return add_problem(installed, bundle, &format!("cannot be read: {error}")),
    };
    for inside in nested {
        let information = match read_of_bundle(local, &inside) {
            Ok(Some(information)) => information,
            Ok(None) => continue,
            Err(_) if has_ending(&inside, &[FRAMEWORK]) => continue,
            Err(why) => {
                add_problem(installed, &inside, &format!("cannot be described: {why}"));
                continue;
            }
        };
        installed.others.push(Application {
            version: information.version,
            identifiers: information.identifier.into_iter().collect(),
            name_in_information: information.name,
            place: Some(bundle.to_path_buf()),
            locked: Some(Locked::NoUninstaller),
            ..Application::new(Source::Bundle, write_name(&inside))
        });
    }
}

fn add_problem(installed: &mut Installed, path: &Path, why: &str) {
    let shown = clean_text(path.as_os_str());
    installed.add_problem(Source::Bundle, format!("'{shown}' {why}"));
}

fn write_name(bundle: &Path) -> String {
    clean_text(bundle.file_stem().unwrap_or(bundle.as_os_str()))
}

pub(super) fn is_a_bundle(path: &Path) -> bool {
    has_ending(path, &[ENDING])
}
