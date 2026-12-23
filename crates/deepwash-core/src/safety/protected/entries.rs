use std::path::{Path, PathBuf};

use super::locator::EntryLocator;
use super::tables::{Tables, VARIABLES_NAMING_FILES};
use crate::platform::{Dirs, VariableLookup};
use crate::safety::comparable_path::ComparablePath;
use crate::safety::forbidden_folder::{ForbiddenFolder, Reach};
use crate::safety::system::System;

pub(super) fn list_protected_folders(
    system: System,
    dirs: &Dirs,
    account_home: Option<&Path>,
    variables: VariableLookup,
) -> Vec<ForbiddenFolder> {
    let tables = Tables::of(system);
    let homes = list_different_homes(system, &dirs.home, account_home);
    let locator = EntryLocator {
        system,
        homes: homes.clone(),
        moved_folders: tables.list_moved_folders(),
        variables,
    };
    let forbid = |path: PathBuf, reach| ForbiddenFolder::new(system, path, reach);
    let openings = list_openings(system, tables, account_home);
    let mut folders = Vec::new();
    for entry in tables.list_home_subtrees() {
        let places = locator.locate_in_homes(entry);
        folders.extend(places.map(|path| forbid(path, Reach::Subtree)));
    }
    for variable in VARIABLES_NAMING_FILES {
        let files = locator.locate_named_files(variable);
        folders.extend(files.map(|path| forbid(path, Reach::Subtree)));
    }
    for entry in tables.subtrees {
        let may_be_home = tables.administrator_homes.contains(entry);
        let places = locator.locate_in_system(entry);
        folders.extend(
            places.map(|path| forbid(path, Reach::Subtree).open_for(openings.clone(), may_be_home)),
        );
    }
    folders.extend(
        homes
            .iter()
            .map(|home| forbid(home.to_path_buf(), Reach::DirectContents)),
    );
    folders.extend([
        forbid(dirs.config.clone(), Reach::Subtree),
        forbid(dirs.state.clone(), Reach::Subtree),
        forbid(dirs.cache.clone(), Reach::Exact),
    ]);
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

fn list_different_homes<'a>(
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
