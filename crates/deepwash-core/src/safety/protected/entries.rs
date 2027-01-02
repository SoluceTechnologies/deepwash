use std::path::{Path, PathBuf};

use super::every_home::EveryHome;
use super::locator::EntryLocator;
use super::tables::{Tables, VARIABLES_NAMING_FILES};
use crate::platform::Dirs;
use crate::safety::comparable_path::ComparablePath;
use crate::safety::forbidden_folder::{ForbiddenFolder, Reach};
use crate::safety::system::System;

pub(super) fn list_home_folders(locator: &EntryLocator) -> Vec<ForbiddenFolder> {
    let forbid = |path: PathBuf, reach| ForbiddenFolder::new(locator.system, path, reach);
    let mut folders = Vec::new();
    for entry in Tables::of(locator.system).list_home_subtrees() {
        let places = locator.locate_in_homes(entry);
        folders.extend(places.map(|path| forbid(path, Reach::Subtree).open_caches_of_row(entry)));
    }
    for variable in VARIABLES_NAMING_FILES {
        let files = locator.locate_named_files(variable);
        folders.extend(files.map(|path| forbid(path, Reach::Subtree)));
    }
    for home in &locator.homes {
        folders.push(forbid(home.to_path_buf(), Reach::DirectContents));
    }
    folders
}

pub(super) fn list_own_folders(system: System, dirs: &Dirs) -> [ForbiddenFolder; 3] {
    [
        (&dirs.config, Reach::Subtree),
        (&dirs.state, Reach::Subtree),
        (&dirs.cache, Reach::Exact),
    ]
    .map(|(path, reach)| ForbiddenFolder::new(system, path.clone(), reach))
}

pub(super) fn list_system_folders(
    locator: &EntryLocator,
    account_home: Option<&Path>,
) -> Vec<ForbiddenFolder> {
    let tables = Tables::of(locator.system);
    let openings = list_openings(locator.system, tables, account_home);
    let forbid = |path: PathBuf, reach| ForbiddenFolder::new(locator.system, path, reach);
    let mut folders = Vec::new();
    for entry in tables.subtrees {
        let may_be_home = tables.administrator_homes.contains(entry);
        let places = locator.locate_in_system(entry);
        folders.extend(
            places.map(|path| forbid(path, Reach::Subtree).open_for(openings.clone(), may_be_home)),
        );
    }
    for (entries, reach) in [
        (tables.folders_of_homes, Reach::DirectContents),
        (tables.exact, Reach::Exact),
    ] {
        for entry in entries {
            let places = locator.locate_in_system(entry);
            folders.extend(places.map(|path| forbid(path, reach)));
        }
    }
    folders
}

pub(super) fn list_folders_of_homes(locator: &EntryLocator) -> Vec<EveryHome> {
    let entries = Tables::of(locator.system).folders_of_homes.iter();
    entries
        .flat_map(|entry| locator.locate_in_system(entry))
        .map(|folder| EveryHome::new(locator.system, folder))
        .collect()
}

pub(super) fn list_different_homes<'a>(
    system: System,
    variable_home: &'a Path,
    account_home: Option<&'a Path>,
) -> Vec<&'a Path> {
    let compare = |path| ComparablePath::new(system, path);
    let other_home = account_home.filter(|home| compare(home) != compare(variable_home));
    [variable_home].into_iter().chain(other_home).collect()
}

fn list_openings(
    system: System,
    tables: &Tables,
    account_home: Option<&Path>,
) -> Vec<ComparablePath> {
    tables
        .open_inside_subtrees
        .iter()
        .map(Path::new)
        .chain(account_home)
        .map(|path| ComparablePath::new(system, path))
        .collect()
}
