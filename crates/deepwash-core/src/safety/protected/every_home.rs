use std::path::{Path, PathBuf};

use super::open_caches::split_exactly;
use super::tables::Tables;
use crate::safety::comparable_path::ComparablePath;
use crate::safety::disk_place::DiskPlace;
use crate::safety::forbidden_folder::{ForbiddenFolder, Overlap, Reach};
use crate::safety::system::System;

#[derive(Debug)]
struct HomeRow {
    path: PathBuf,
    names: ComparablePath,
}

#[derive(Debug)]
pub(in crate::safety) struct EveryHome {
    system: System,
    folder_of_homes: ForbiddenFolder,
    rows: Vec<HomeRow>,
}

impl EveryHome {
    pub fn new(system: System, folder_of_homes: PathBuf) -> Self {
        let make_row = |entry| {
            let path = system.write_path(entry);
            HomeRow {
                names: ComparablePath::new(system, &path),
                path,
            }
        };
        let entries = Tables::of(system).list_home_subtrees();
        Self {
            system,
            folder_of_homes: ForbiddenFolder::new(system, folder_of_homes, Reach::Exact),
            rows: entries.into_iter().map(make_row).collect(),
        }
    }

    pub fn learn_from_disk(&mut self) {
        self.folder_of_homes.learn_from_disk();
    }

    pub fn find_overlap_by_path(
        &self,
        path: &Path,
        item: &ComparablePath,
        open_home: Option<&[String]>,
    ) -> Option<(PathBuf, Overlap)> {
        let depth = self.folder_of_homes.count_names_below(item)?;
        self.compare(path, item, depth, open_home)
    }

    pub fn find_what_it_is_or_holds(
        &self,
        place: &Path,
        names: &ComparablePath,
    ) -> Option<PathBuf> {
        if self.folder_of_homes.count_names_below(names)? == 1 {
            return Some(place.to_path_buf());
        }
        let (folder, overlap) = self.find_overlap_by_path(place, names, None)?;
        matches!(overlap, Overlap::Same | Overlap::Holds).then_some(folder)
    }

    pub fn find_overlap_on_disk(
        &self,
        path: &Path,
        place: &DiskPlace,
        open_home: Option<&[String]>,
    ) -> Option<(PathBuf, Overlap)> {
        let depth = self.folder_of_homes.count_names_below_on_disk(place)?;
        let item = ComparablePath::new(self.system, path);
        self.compare(path, &item, depth, open_home)
    }

    fn compare(
        &self,
        path: &Path,
        item: &ComparablePath,
        depth: usize,
        open_home: Option<&[String]>,
    ) -> Option<(PathBuf, Overlap)> {
        let names_below_home = item.last_names(depth.checked_sub(1)?);
        if names_below_home.is_empty() {
            return None;
        }
        let home = self.write_home(path, names_below_home.len())?;
        let find_overlap = |row: &HomeRow| {
            let overlap = compare_names(row.names.names(), names_below_home)?;
            let folder = self.system.join(home.as_os_str(), row.path.as_os_str());
            Some((folder, overlap))
        };
        let is_directly_inside = names_below_home.len() == 1;
        let is_open = open_home
            .is_some_and(|open_home| self.is_below_home(path, names_below_home.len(), open_home));
        self.rows
            .iter()
            .filter_map(find_overlap)
            .find(|(_, overlap)| !is_open || *overlap != Overlap::Inside)
            .or_else(|| is_directly_inside.then(|| (home.clone(), Overlap::DirectlyInside)))
    }

    fn is_below_home(&self, path: &Path, depth: usize, home: &[String]) -> bool {
        split_exactly(self.system, path).is_some_and(|names| {
            let names_of_home = names.len().checked_sub(depth);
            names_of_home.is_some_and(|count| names[..count] == *home)
        })
    }

    fn write_home(&self, path: &Path, names_after: usize) -> Option<PathBuf> {
        let names = self.system.split_names(path);
        let person = names.iter().rev().nth(names_after)?;
        let folder_of_homes = self.folder_of_homes.path().as_os_str();
        Some(self.system.join(folder_of_homes, person.as_ref()))
    }
}

fn compare_names(row: &[Vec<u8>], item: &[Vec<u8>]) -> Option<Overlap> {
    if row == item {
        Some(Overlap::Same)
    } else if item.starts_with(row) {
        Some(Overlap::Inside)
    } else if row.starts_with(item) {
        Some(Overlap::Holds)
    } else {
        None
    }
}
