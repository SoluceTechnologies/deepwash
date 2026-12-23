mod entries;
mod linux;
mod locator;
mod macos;
mod names;
pub(super) mod tables;
mod windows;

use std::io;
use std::path::Path;

use self::entries::list_protected_folders;
use self::names::{find_protected_child, find_protected_name};
use self::tables::Tables;
use super::Refusal;
use super::comparable_path::ComparablePath;
use super::forbidden_folder::{ForbiddenFolder, Overlap};
use super::location::{Location, explain_read_error};
use super::system::System;
use crate::platform::{Dirs, Kind, VariableLookup};

#[derive(Debug)]
pub(super) struct ProtectedPaths {
    system: System,
    account_home: Option<ComparablePath>,
    names: Vec<&'static str>,
    folders: Vec<ForbiddenFolder>,
}

impl ProtectedPaths {
    pub fn plan(
        system: System,
        dirs: &Dirs,
        account_home: Option<&Path>,
        variables: VariableLookup,
    ) -> Self {
        let tables = Tables::of(system);
        Self {
            system,
            account_home: account_home.map(|home| ComparablePath::new(system, home)),
            names: tables.list_names_protected_anywhere(),
            folders: list_protected_folders(system, dirs, account_home, variables),
        }
    }

    pub fn learn_from_disk(&mut self) {
        for folder in &mut self.folders {
            folder.learn_from_disk();
        }
    }

    pub fn check(&self, location: &Location) -> Result<(), Refusal> {
        self.check_path(&location.path)?;
        self.check_on_disk(location)?;
        if location.meta.kind != Kind::Dir {
            return Ok(());
        }
        self.check_children(&location.path)
            .map_err(|source| explain_read_error(&location.path, source))?
    }

    pub fn check_path(&self, path: &Path) -> Result<(), Refusal> {
        let item = ComparablePath::new(self.system, path);
        if item.is_filesystem_root() {
            return Err(protect(path, path, Overlap::Same));
        }
        if item.network_share().is_some() && item.network_share() != self.find_home_share() {
            return Err(Refusal::OtherShare {
                path: path.to_path_buf(),
            });
        }
        for folder in &self.folders {
            if let Some(overlap) = folder.find_overlap_by_path(&item) {
                return Err(protect(path, folder.path(), overlap));
            }
        }
        if let Some(name) = find_protected_name(&self.names, item.names()) {
            return Err(protect(path, Path::new(&name), Overlap::Inside));
        }
        Ok(())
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
        Ok(())
    }

    fn check_children(&self, folder: &Path) -> io::Result<Result<(), Refusal>> {
        Ok(match find_protected_child(&self.names, folder)? {
            Some(child) => Err(protect(folder, &child, Overlap::Holds)),
            None => Ok(()),
        })
    }
}

fn protect(path: &Path, folder: &Path, overlap: Overlap) -> Refusal {
    Refusal::Protected {
        path: path.to_path_buf(),
        folder: folder.to_path_buf(),
        overlap,
    }
}
