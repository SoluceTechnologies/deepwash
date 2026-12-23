mod entries;
pub(super) mod every_home;
mod linux;
mod locator;
mod macos;
mod names;
pub(super) mod tables;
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
use self::tables::Tables;
use self::windows_drives::WindowsDrives;
use super::Refusal;
use super::comparable_path::ComparablePath;
use super::forbidden_folder::{ForbiddenFolder, Overlap, Reach};
use super::location::{Location, explain_read_error};
use super::system::System;
use crate::platform::{Dirs, Kind, VariableLookup};

#[derive(Debug)]
pub(super) struct ProtectedPaths {
    system: System,
    account_home: Option<ComparablePath>,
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

    pub fn learn_from_disk(&mut self) {
        for folder in &mut self.folders {
            folder.learn_from_disk();
        }
        for folder in &mut self.folders_of_homes {
            folder.learn_from_disk();
        }
    }

    pub fn check(&self, location: &Location) -> Result<(), Refusal> {
        for spelling in &location.spellings {
            self.check_spelling(spelling, &location.path)?;
        }
        self.check_on_disk(location)?;
        if location.meta.kind != Kind::Dir {
            return Ok(());
        }
        self.check_children(&location.path)
            .map_err(|source| explain_read_error(&location.path, source))?
    }

    #[cfg(test)]
    pub fn check_path(&self, path: &Path) -> Result<(), Refusal> {
        self.check_spelling(path, path)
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

    fn check_spelling(&self, path: &Path, real_path: &Path) -> Result<(), Refusal> {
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
            if let Some(overlap) = folder.find_overlap_by_path(&spelling, &item) {
                return Err(protect(path, folder.path(), overlap));
            }
        }
        for folder in &self.folders_of_homes {
            if let Some((place, overlap)) = folder.find_overlap_by_path(path, &spelling) {
                return Err(protect(path, &place, overlap));
            }
        }
        self.check_names(path)
    }

    fn find_home_share(&self) -> Option<&[u8]> {
        self.account_home.as_ref()?.network_share()
    }

    fn check_on_disk(&self, location: &Location) -> Result<(), Refusal> {
        let item = ComparablePath::new(self.system, &location.path);
        for folder in &self.folders {
            if let Some(overlap) = folder.find_overlap_on_disk(&item, &location.place) {
                return Err(protect(&location.path, folder.path(), overlap));
            }
        }
        for folder in &self.folders_of_homes {
            let found = folder.find_overlap_on_disk(&location.path, &location.place);
            if let Some((place, overlap)) = found {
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
