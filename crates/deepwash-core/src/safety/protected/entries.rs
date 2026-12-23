use std::ffi::OsString;
use std::path::PathBuf;

use super::tables::{MovedFolder, Tables};
use crate::platform::{Dirs, VariableLookup};
use crate::safety::comparable_path::ComparablePath;
use crate::safety::forbidden_folder::{ForbiddenFolder, Reach};
use crate::safety::spelling::is_full_path;
use crate::safety::system::System;

const USUAL_DRIVE: &str = "C:";

pub(super) fn list_protected_folders(
    system: System,
    tables: &Tables,
    dirs: &Dirs,
    variables: VariableLookup,
) -> Vec<ForbiddenFolder> {
    let locator = EntryLocator {
        system,
        dirs,
        moved_folders: tables.list_moved_folders(),
        variables,
    };
    let openings = locator.list_openings(tables);
    let mut folders = Vec::new();
    for entry in tables.list_home_subtrees() {
        let places = locator.locate_in_home(entry);
        folders.extend(places.map(|path| ForbiddenFolder::new(system, path, Reach::Subtree)));
    }
    for entry in tables.subtrees {
        let may_be_home = tables.administrator_homes.contains(entry);
        folders.extend(locator.locate_in_system(entry).map(|path| {
            ForbiddenFolder::new(system, path, Reach::Subtree)
                .open_for(openings.clone(), may_be_home)
        }));
    }
    folders.extend([
        ForbiddenFolder::new(system, dirs.home.clone(), Reach::DirectContents),
        ForbiddenFolder::new(system, dirs.config.clone(), Reach::Subtree),
        ForbiddenFolder::new(system, dirs.state.clone(), Reach::Subtree),
        ForbiddenFolder::new(system, dirs.cache.clone(), Reach::Exact),
    ]);
    for entry in tables.exact {
        let places = locator.locate_in_system(entry);
        folders.extend(places.map(|path| ForbiddenFolder::new(system, path, Reach::Exact)));
    }
    folders
}

struct EntryLocator<'a> {
    system: System,
    dirs: &'a Dirs,
    moved_folders: Vec<MovedFolder>,
    variables: VariableLookup<'a>,
}

impl EntryLocator<'_> {
    fn list_openings(&self, tables: &Tables) -> Vec<ComparablePath> {
        tables
            .open_inside_subtrees
            .iter()
            .map(PathBuf::from)
            .chain([self.dirs.home.clone()])
            .map(|path| ComparablePath::new(self.system, &path))
            .collect()
    }

    fn locate_in_home(&self, entry: &'static str) -> impl Iterator<Item = PathBuf> {
        let mut usual = self.dirs.home.clone().into_os_string();
        usual.push("/");
        usual.push(entry);
        [usual.into()].into_iter().chain(self.locate_moved(entry))
    }

    fn locate_in_system(&self, entry: &'static str) -> impl Iterator<Item = PathBuf> {
        [entry.into()]
            .into_iter()
            .chain(self.locate_on_home_drive(entry))
            .chain(self.locate_moved(entry))
    }

    fn locate_moved(&self, entry: &'static str) -> impl Iterator<Item = PathBuf> {
        self.moved_folders
            .iter()
            .filter_map(move |(usual, variable)| {
                let rest = strip_folder(entry, usual)?;
                let mut moved = (self.variables)(variable)?;
                moved.push(rest);
                self.keep_full_path(moved)
            })
    }

    fn locate_on_home_drive(&self, entry: &str) -> Option<PathBuf> {
        let rest = strip_folder(entry, USUAL_DRIVE)?;
        let home = self.dirs.home.to_string_lossy();
        let drive = home
            .get(..USUAL_DRIVE.len())
            .filter(|start| start.ends_with(':'))?;
        self.keep_full_path(format!("{drive}{rest}").into())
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
