use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::platform::{RunningPrograms, normalize_for_comparison, resolve_path};

const FOLDER_OF_UNITS: &str = "systemd/system";
const UNIT: &str = "service";
const FOLDERS_OF_PROGRAMS: [&str; 3] = ["bin", "sbin", "games"];

#[derive(Default)]
pub(super) struct PackageFiles {
    pub files: Vec<PathBuf>,
    pub folders: Vec<PathBuf>,
    pub programs: Vec<String>,
    pub units: Vec<PathBuf>,
}

impl PackageFiles {
    pub fn of_packages(listed: Vec<PathBuf>) -> Self {
        let mut real_folders: HashMap<PathBuf, PathBuf> = HashMap::new();
        let mut files = Vec::new();
        let mut programs = Vec::new();
        let mut units = Vec::new();
        for listed in listed {
            let is_folder = listed.symlink_metadata().is_ok_and(|found| found.is_dir());
            let names = listed.parent().zip(listed.file_name());
            let Some((folder, name)) = names.filter(|_| !is_folder) else {
                continue;
            };
            let real = real_folders.entry(folder.to_path_buf());
            let real = real
                .or_insert_with(|| resolve_path(folder).unwrap_or_else(|_| folder.to_path_buf()));
            if holds_programs(real) {
                programs.extend(name.to_str().map(str::to_string));
            }
            let file = real.join(name);
            if real.ends_with(FOLDER_OF_UNITS) && file.extension().is_some_and(|it| it == UNIT) {
                units.push(file.clone());
            }
            files.push(file);
        }
        Self {
            files,
            folders: Vec::new(),
            programs,
            units,
        }
    }

    pub fn of_a_snap(name: &str, places: Vec<PathBuf>, folder_of_units: &Path) -> Self {
        let start = format!("snap.{name}.");
        let is_its_unit = |file: &PathBuf| {
            let name = file.file_name().and_then(|name| name.to_str());
            name.is_some_and(|name| name.starts_with(&start) && name.ends_with(UNIT))
        };
        let entries = fs::read_dir(folder_of_units)
            .into_iter()
            .flatten()
            .flatten();
        Self {
            units: entries
                .map(|entry| entry.path())
                .filter(is_its_unit)
                .collect(),
            ..Self::in_folders(places)
        }
    }

    pub fn find_service_of(&self, program: &str) -> Option<String> {
        let unit = self
            .units
            .iter()
            .find(|unit| fs::read_to_string(unit).is_ok_and(|content| content.contains(program)))?;
        unit.file_name()?.to_str().map(str::to_string)
    }

    pub fn in_folders(folders: Vec<PathBuf>) -> Self {
        Self {
            folders,
            ..Self::default()
        }
    }

    pub fn find_running(&self, running: &RunningPrograms) -> Option<String> {
        let inside = self.folders.iter();
        let mut inside = inside.filter_map(|folder| running.find_inside(folder));
        if let Some(name) = inside.next() {
            return Some(name.to_string());
        }
        let files = self.files.iter().map(|file| normalize_for_comparison(file));
        let files: HashSet<PathBuf> = files.collect();
        let folders = self.folders.iter();
        let folders: Vec<PathBuf> = folders
            .map(|folder| normalize_for_comparison(folder))
            .collect();
        let is_its_file = |file: &Path| {
            files.contains(file) || folders.iter().any(|folder| file.starts_with(folder))
        };
        let started = running.find_started_from(is_its_file);
        let started = started.or_else(|| running.find_named(&self.programs));
        started.map(str::to_string)
    }
}

fn holds_programs(folder: &Path) -> bool {
    let name = folder.file_name().and_then(|name| name.to_str());
    name.is_some_and(|name| FOLDERS_OF_PROGRAMS.contains(&name))
}
