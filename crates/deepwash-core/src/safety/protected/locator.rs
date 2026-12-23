use std::env;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use super::tables::{MovedFolder, Tables};
use crate::platform::VariableLookup;
use crate::safety::spelling::is_full_path;
use crate::safety::system::System;

const USUAL_DRIVE: &str = "C:";

pub(super) struct EntryLocator<'a> {
    pub system: System,
    pub homes: Vec<&'a Path>,
    moved_folders: Vec<MovedFolder>,
    variables: VariableLookup<'a>,
}

impl<'a> EntryLocator<'a> {
    pub fn new(system: System, homes: Vec<&'a Path>, variables: VariableLookup<'a>) -> Self {
        Self {
            system,
            homes,
            moved_folders: Tables::of(system).list_moved_folders(),
            variables,
        }
    }

    pub fn locate_in_homes(&self, entry: &'static str) -> impl Iterator<Item = PathBuf> {
        let below = self.system.write_path(entry);
        self.homes
            .iter()
            .map(move |home| self.system.join(home.as_os_str(), below.as_os_str()))
            .chain(self.locate_moved(entry))
    }

    pub fn locate_in_system(&self, entry: &'static str) -> impl Iterator<Item = PathBuf> {
        [self.system.write_path(entry)]
            .into_iter()
            .chain(self.locate_on_home_drives(entry))
            .chain(self.locate_moved(entry))
    }

    pub fn locate_named_files(&self, variable: &str) -> impl Iterator<Item = PathBuf> {
        let value = (self.variables)(variable).unwrap_or_default();
        let listed_files: Vec<_> = env::split_paths(&value).collect();
        [value.into()]
            .into_iter()
            .chain(listed_files)
            .flat_map(|file: PathBuf| self.expand_home(file))
            .filter_map(|file| self.keep_full_path(file.into()))
    }

    fn expand_home(&self, file: PathBuf) -> Vec<PathBuf> {
        match file.strip_prefix("~") {
            Ok(rest) => self
                .homes
                .iter()
                .map(|home| self.system.join(home.as_os_str(), rest.as_os_str()))
                .collect(),
            Err(_) => vec![file],
        }
    }

    fn locate_moved(&self, entry: &'static str) -> impl Iterator<Item = PathBuf> {
        self.moved_folders
            .iter()
            .filter_map(move |(usual, variable)| {
                let rest = strip_folder(entry, usual)?;
                let moved = (self.variables)(variable)?;
                if rest.is_empty() {
                    return self.keep_full_path(moved);
                }
                let below = self.system.write_path(rest.trim_start_matches('/'));
                self.keep_full_path(self.system.join(&moved, below.as_os_str()).into())
            })
    }

    fn locate_on_home_drives(&self, entry: &'static str) -> impl Iterator<Item = PathBuf> {
        self.homes.iter().filter_map(move |home| {
            let rest = strip_folder(entry, USUAL_DRIVE)?;
            let home = home.to_string_lossy();
            let drive = home
                .get(..USUAL_DRIVE.len())
                .filter(|start| start.ends_with(':'))?;
            self.keep_full_path(self.system.write_path(&format!("{drive}{rest}")).into())
        })
    }

    fn keep_full_path(&self, path: OsString) -> Option<PathBuf> {
        is_full_path(self.system, &path.to_string_lossy()).then(|| path.into())
    }
}

fn strip_folder<'a>(entry: &'a str, folder: &str) -> Option<&'a str> {
    entry
        .strip_prefix(folder)
        .filter(|rest| rest.is_empty() || rest.starts_with('/'))
}
