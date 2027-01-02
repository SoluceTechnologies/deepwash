mod entries;
pub(super) mod every_home;
mod linux;
mod locator;
mod macos;
mod names;
pub(super) mod open_caches;
pub(super) mod package_rows;
pub(super) mod packages;
pub(super) mod profile_caches;
mod shown;
pub(super) mod tables;
mod trash_to_empty;
mod windows;
mod windows_drives;

use std::io;
use std::path::{Path, PathBuf};

use self::entries::{
    list_different_homes, list_folders_of_homes, list_home_folders, list_own_folders,
    list_system_folders,
};
use self::every_home::EveryHome;
use self::locator::EntryLocator;
pub(super) use self::names::is_protected_name;
use self::names::{find_protected_child, find_protected_name};
use self::open_caches::{ExactSpellings, split_exactly};
use self::shown::Shown;
use self::tables::Tables;
use self::windows_drives::WindowsDrives;
use super::Refusal;
use super::comparable_path::ComparablePath;
use super::forbidden_folder::{ForbiddenFolder, Overlap, Reach};
use super::location::{Location, explain_read_error};
use super::system::System;
use super::unasked_mount::ServedMounts;
use crate::model::Method;
use crate::platform::{Dirs, Kind, VariableLookup};

#[derive(Debug)]
pub(super) struct ProtectedPaths {
    system: System,
    account_home: Option<ComparablePath>,
    own_home: Option<Vec<String>>,
    names: Vec<&'static str>,
    folders: Vec<ForbiddenFolder>,
    folders_of_homes: Vec<EveryHome>,
    windows_drives: Option<WindowsDrives>,
}

impl ProtectedPaths {
    pub fn plan(
        system: System,
        dirs: &Dirs,
        account_home: Option<&Path>,
        variables: VariableLookup,
    ) -> Self {
        let homes = list_different_homes(system, &dirs.home, account_home);
        let locator = EntryLocator::new(system, homes, variables);
        let mut folders = list_home_folders(&locator);
        folders.extend(list_own_folders(system, dirs));
        folders.extend(list_system_folders(&locator, account_home));
        Self {
            account_home: account_home.map(|home| ComparablePath::new(system, home)),
            own_home: split_exactly(system, account_home.unwrap_or(&dirs.home)),
            folders,
            folders_of_homes: list_folders_of_homes(&locator),
            windows_drives: (system == System::Linux).then(WindowsDrives::plan),
            ..Self::plan_for_anyone(system)
        }
    }

    fn plan_for_anyone(system: System) -> Self {
        let locator = EntryLocator::new(system, Vec::new(), &|_| None);
        Self {
            system,
            account_home: None,
            own_home: None,
            names: Tables::of(system).list_names_protected_anywhere(),
            folders: list_system_folders(&locator, None),
            folders_of_homes: list_folders_of_homes(&locator),
            windows_drives: None,
        }
    }

    pub fn add_home_entries(&mut self, entries: Vec<PathBuf>) {
        let system = self.system;
        let protect_entry = |entry| ForbiddenFolder::new(system, entry, Reach::Exact);
        self.folders.extend(entries.into_iter().map(protect_entry));
    }

    pub fn learn_from_disk(&mut self, served: &ServedMounts) {
        for folder in &mut self.folders {
            folder.learn_without_asking(served);
        }
        for folder in &mut self.folders_of_homes {
            folder.learn_from_disk();
        }
    }

    pub fn check<'a>(
        &self,
        location: &'a Location,
        method: Method,
    ) -> Result<Option<&'a Path>, Refusal> {
        let item = self.show(&location.spellings, method);
        for spelling in &location.spellings {
            self.check_spelling(spelling, &location.path, &item)?;
        }
        self.check_on_disk(location, &item)?;
        if location.meta.kind == Kind::Dir {
            self.check_children(&location.path)
                .map_err(|source| explain_read_error(&location.path, source))??;
        }
        self.find_opened_row(location, &item.spellings)
    }

    pub fn check_path(&self, path: &Path) -> Result<(), Refusal> {
        self.check_path_for(path, Method::Delete)
    }

    pub fn check_path_for(&self, path: &Path, method: Method) -> Result<(), Refusal> {
        let spellings = [path.to_path_buf()];
        let item = self.show(&spellings, method);
        self.check_spelling(path, path, &item)
    }

    pub fn find_what_it_is_or_holds(&self, place: &Path) -> Option<PathBuf> {
        let names = ComparablePath::new(self.system, place);
        if names.is_filesystem_root() {
            return Some(place.to_path_buf());
        }
        let mut folders = self.folders.iter();
        if let Some(folder) = folders.find(|folder| folder.is_at_or_below(&names)) {
            return Some(folder.path().to_path_buf());
        }
        let mut homes = self.folders_of_homes.iter();
        homes.find_map(|homes| homes.find_what_it_is_or_holds(place, &names))
    }

    pub fn list_names_inside(&self, folder: &Path) -> &[&'static str] {
        let drives = self.windows_drives.as_ref();
        let windows_names = drives.and_then(|drives| drives.list_names_for(folder));
        windows_names.unwrap_or(&self.names)
    }

    pub fn check_names(&self, path: &Path) -> Result<(), Refusal> {
        let path_names = ComparablePath::new(self.system, path);
        match find_protected_name(&self.names, path_names.names()) {
            Some(name) => Err(protect(path, Path::new(&name), Overlap::Inside)),
            None => Ok(()),
        }
    }

    fn show<'run>(&'run self, spellings: &'run [PathBuf], method: Method) -> Shown<'run> {
        Shown::read(self.system, self.own_home.as_deref(), spellings, method)
    }

    fn check_spelling(&self, path: &Path, real_path: &Path, shown: &Shown) -> Result<(), Refusal> {
        let spelling = ComparablePath::new(self.system, path);
        let item = ComparablePath::new(self.system, real_path);
        if spelling.is_filesystem_root() {
            return Err(protect(path, path, Overlap::Same));
        }
        let share = spelling.network_share();
        if share.is_some() && share != self.find_home_share() {
            return Err(Refusal::OtherShare {
                path: path.to_path_buf(),
            });
        }
        if let Some(drives) = &self.windows_drives {
            drives.check_path(path)?;
        }
        for folder in &self.folders {
            let overlap = folder.find_overlap_by_path(&spelling, &item);
            if let Some(overlap) = overlap.filter(|found| !shown.is_open_in(folder, *found)) {
                return Err(protect(path, folder.path(), overlap));
            }
        }
        let open_home = self.find_open_home(&shown.spellings);
        for folder in &self.folders_of_homes {
            let found = folder.find_overlap_by_path(path, &spelling, open_home);
            if let Some((place, overlap)) = found.filter(|found| !shown.is_open_in_home(found)) {
                return Err(protect(path, &place, overlap));
            }
        }
        self.check_names(path)
    }

    fn find_home_share(&self) -> Option<&[u8]> {
        self.account_home.as_ref()?.network_share()
    }

    fn find_open_home(&self, item: &ExactSpellings) -> Option<&[String]> {
        let mut folders = self.folders.iter();
        let is_open = folders.any(|folder| folder.opens_a_cache_for(item));
        self.own_home.as_deref().filter(|_| is_open)
    }

    fn find_opened_row<'a>(
        &self,
        location: &'a Location,
        item: &ExactSpellings,
    ) -> Result<Option<&'a Path>, Refusal> {
        let path = &location.path;
        let opening_rows = self
            .folders
            .iter()
            .filter(|folder| folder.opens_a_cache_for(item));
        let places = opening_rows.map(|row| {
            row.find_only_place_above(path, &location.place)
                .ok_or_else(|| protect(path, row.path(), Overlap::Inside))
        });
        let places = places.collect::<Result<Vec<_>, _>>()?;
        Ok(places
            .into_iter()
            .min_by_key(|place| place.components().count()))
    }

    fn check_on_disk(&self, location: &Location, shown: &Shown) -> Result<(), Refusal> {
        let item = ComparablePath::new(self.system, &location.path);
        for folder in &self.folders {
            let overlap = folder.find_overlap_on_disk(&item, &location.place);
            if let Some(overlap) = overlap.filter(|found| !shown.is_open_in(folder, *found)) {
                return Err(protect(&location.path, folder.path(), overlap));
            }
        }
        let open_home = self.find_open_home(&shown.spellings);
        for folder in &self.folders_of_homes {
            let found = folder.find_overlap_on_disk(&location.path, &location.place, open_home);
            if let Some((place, overlap)) = found.filter(|found| !shown.is_open_in_home(found)) {
                return Err(protect(&location.path, &place, overlap));
            }
        }
        Ok(())
    }

    fn check_children(&self, folder: &Path) -> io::Result<Result<(), Refusal>> {
        Ok(
            match find_protected_child(self.list_names_inside(folder), folder)? {
                Some(child) => Err(protect(folder, &child, Overlap::Holds)),
                None => Ok(()),
            },
        )
    }
}

fn protect(path: &Path, folder: &Path, overlap: Overlap) -> Refusal {
    Refusal::Protected {
        path: path.to_path_buf(),
        folder: folder.to_path_buf(),
        overlap,
    }
}
