use std::io;
use std::path::{Path, PathBuf};

use super::answer::accepts_values;
use super::command_line::fill;
use super::row::OwnerRow;
use super::system_program::SystemPrograms;
use super::table::{find_row, find_row_here};
use crate::model::OwnerCommand;
use crate::platform::{Kind, metadata, normalize_for_comparison, resolve_path};
use crate::safety::{System, resolve_existing_part};

const START_IN_THE_HOME: &str = "~/";
const START_IN_LOCAL_DATA: &str = "%LOCALAPPDATA%/";
const STARTS_IN_THE_SYSTEM: [&str; 2] = ["%SystemRoot%/", "/"];

pub(crate) struct OwnerFolders<'a> {
    pub home: &'a Path,
    pub local_data: &'a Path,
    pub only_entry: Option<&'a str>,
}

impl OwnerFolders<'_> {
    pub(super) fn locate(&self, pattern: &str, root: &Path, values: &[String]) -> Option<PathBuf> {
        let below = |start: &str| pattern.strip_prefix(start);
        below(START_IN_THE_HOME)
            .map(|names| join(self.home, names, values))
            .or_else(|| Some(join(self.local_data, below(START_IN_LOCAL_DATA)?, values)))
            .or_else(|| locate_in_the_system(pattern, root, values))
    }

    pub(crate) fn list_in_the_home(&self, row: &OwnerRow) -> Vec<PathBuf> {
        let patterns = row.also_changes.iter().copied();
        let patterns = patterns.chain([row.empties.write()]);
        let patterns = patterns.filter(|pattern| is_in_the_home(pattern));
        patterns
            .filter_map(|pattern| self.locate(pattern, Path::new(""), &[]))
            .collect()
    }
}

pub(crate) fn accepts_values_of(command: OwnerCommand, values: &[String]) -> bool {
    find_row_here(command).is_some_and(|row| accepts_values(row, values))
}

pub(crate) fn opens_system_folder(command: OwnerCommand, values: &[String], real: &Path) -> bool {
    let Some(row) = find_row(command, System::CURRENT) else {
        return false;
    };
    if !accepts_values(row, values) {
        return false;
    }
    let root = SystemPrograms::of_this_computer().root;
    let folders = row
        .also_changes
        .iter()
        .copied()
        .chain([row.empties.write()]);
    let mut folders = folders.filter_map(|pattern| locate_in_the_system(pattern, &root, values));
    let real = normalize_for_comparison(real);
    folders.any(|folder| normalize_for_comparison(&folder) == real)
}

pub(super) fn is_in_the_home(pattern: &str) -> bool {
    let mut starts = [START_IN_THE_HOME, START_IN_LOCAL_DATA].into_iter();
    starts.any(|start| pattern.starts_with(start))
}

pub(super) fn was_never_made(folder: &Path) -> bool {
    let mut way = folder.ancestors();
    let nearest = way.find_map(|above| metadata(above).ok());
    nearest.is_some_and(|nearest| nearest.kind == Kind::Dir)
}

pub(super) fn locate_in_the_system(
    pattern: &str,
    root: &Path,
    values: &[String],
) -> Option<PathBuf> {
    Some(join(root, find_below_the_system(pattern)?, values))
}

fn find_below_the_system(pattern: &str) -> Option<&str> {
    let mut starts = STARTS_IN_THE_SYSTEM.iter();
    starts.find_map(|start| pattern.strip_prefix(start))
}

fn join(folder: &Path, below: &str, values: &[String]) -> PathBuf {
    let names = fill(below, "", values);
    let names = names.split('/');
    names.fold(folder.to_path_buf(), |path, name| path.join(name))
}

pub(super) fn add_its_end(folder: PathBuf) -> Vec<PathBuf> {
    let real = resolve_existing_part(&folder);
    if real == folder {
        return vec![folder];
    }
    vec![folder, real]
}

pub(super) fn find_real_place(place: &Path) -> io::Result<Option<PathBuf>> {
    let found = resolve_path(place).and_then(|real| metadata(&real).map(|_| real));
    match found {
        Ok(real) => Ok(Some(real)),
        Err(error)
            if matches!(
                error.kind(),
                io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
            ) =>
        {
            Ok(None)
        }
        Err(error) => Err(error),
    }
}
