use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use crate::platform::{RunningPrograms, normalize_for_comparison, resolve_path};

const FOLDERS_OF_PROGRAMS: [&str; 3] = ["bin", "sbin", "games"];

#[derive(Default)]
pub(super) struct PackageFiles {
    pub files: Vec<PathBuf>,
    pub folders: Vec<PathBuf>,
    pub programs: Vec<String>,
}

impl PackageFiles {
    pub fn of_packages(listed: Vec<PathBuf>) -> Self {
        let mut real_folders: HashMap<PathBuf, PathBuf> = HashMap::new();
        let mut files = Vec::new();
        let mut programs = Vec::new();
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
            files.push(real.join(name));
        }
        Self {
            files,
            folders: Vec::new(),
            programs,
        }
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
