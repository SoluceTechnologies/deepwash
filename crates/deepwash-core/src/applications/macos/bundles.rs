use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use super::information::read_of_bundle;
use crate::applications::local_paths::{LocalPaths, NotLocal};
use crate::applications::machine::Machine;
use crate::applications::{Application, Installed, Locked, Source};
use crate::platform::metadata;
use crate::sanitize::clean_text;

const FOLDER: &str = "Applications";
const EXTENSION: &str = "app";
const DEEPEST_FOLDER: usize = 3;

pub(super) fn list(machine: &Machine) -> Installed {
    let mut search = Search {
        local: &machine.local,
        known: HashSet::new(),
        installed: Installed::default(),
    };
    for place in [machine.root, machine.home] {
        search.look_in(&place.join(FOLDER), DEEPEST_FOLDER);
    }
    search.installed
}

struct Search<'a> {
    local: &'a LocalPaths,
    known: HashSet<PathBuf>,
    installed: Installed,
}

impl Search<'_> {
    fn look_in(&mut self, folder: &Path, depth: usize) {
        let entries = match self.local.list_folder(folder) {
            Ok(entries) => entries,
            Err(problem) => {
                self.add_reason(folder, &problem);
                return;
            }
        };
        for entry in entries {
            let is_bundle = is_a_bundle(&entry);
            let real = match self.local.resolve(&entry) {
                Ok(real) => real,
                Err(NotLocal::Missing) if is_bundle => {
                    self.add_problem(&entry, "leads to a place that is not there");
                    continue;
                }
                Err(problem) => {
                    self.add_reason(&entry, &problem);
                    continue;
                }
            };
            let is_folder = fs::symlink_metadata(&real).is_ok_and(|found| found.is_dir());
            if !is_folder || !self.known.insert(real.clone()) {
                continue;
            }
            if is_bundle || is_a_bundle(&real) {
                self.add_bundle(&real);
            } else if depth > 1 {
                self.look_in(&real, depth - 1);
            }
        }
    }

    fn add_bundle(&mut self, bundle: &Path) {
        let information = match read_of_bundle(self.local, bundle) {
            Ok(information) => information,
            Err(why) => return self.add_problem(bundle, &format!("cannot be described: {why}")),
        };
        let is_mine = metadata(bundle).is_ok_and(|found| found.owner_is_me == Some(true));
        let name = clean_text(bundle.file_stem().unwrap_or(bundle.as_os_str()));
        self.installed.applications.push(Application {
            version: information.version,
            identifiers: information.identifier.into_iter().collect(),
            place: Some(bundle.to_path_buf()),
            locked: (!is_mine).then_some(Locked::OtherOwner),
            ..Application::new(Source::Bundle, name)
        });
    }

    fn add_reason(&mut self, path: &Path, problem: &NotLocal) {
        if let Some(why) = problem.explain(path) {
            self.installed.add_problem(Source::Bundle, why);
        }
    }

    fn add_problem(&mut self, path: &Path, why: &str) {
        let shown = clean_text(path.as_os_str());
        let why = format!("'{shown}' {why}");
        self.installed.add_problem(Source::Bundle, why);
    }
}

fn is_a_bundle(path: &Path) -> bool {
    path.extension()
        .is_some_and(|found| found.eq_ignore_ascii_case(EXTENSION))
}
