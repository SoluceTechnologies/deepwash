use std::collections::BTreeMap;
use std::io;
use std::ops::Bound;
use std::path::{Path, PathBuf};

use super::system::{normalize_for_comparison, read_mounts};

#[derive(Debug, Clone)]
pub(crate) struct Mount {
    pub path: PathBuf,
    pub is_known_as_remote: bool,
}

#[cfg(test)]
impl Mount {
    pub fn on_a_local_disk(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            is_known_as_remote: false,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Mounts {
    by_normalized_path: BTreeMap<PathBuf, Mount>,
}

impl Mounts {
    pub fn load() -> io::Result<Self> {
        Self::from_entries(read_mounts()?)
    }

    pub(crate) fn from_entries(entries: Vec<Mount>) -> io::Result<Self> {
        if entries.is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "the system returned an empty list of mounted filesystems",
            ));
        }
        let by_normalized_path = entries
            .into_iter()
            .map(|mount| (normalize_for_comparison(&mount.path), mount))
            .collect();
        Ok(Self { by_normalized_path })
    }

    pub fn at_or_below(&self, path: &Path) -> Option<&Path> {
        let path = normalize_for_comparison(path);
        let from_path_onwards = (Bound::Included(path.as_path()), Bound::Unbounded);
        let (candidate, mount) = self
            .by_normalized_path
            .range::<Path, _>(from_path_onwards)
            .next()?;
        candidate.starts_with(&path).then_some(mount.path.as_path())
    }

    pub(crate) fn is_mount_point(&self, path: &Path) -> bool {
        self.by_normalized_path
            .contains_key(&normalize_for_comparison(path))
    }

    pub(crate) fn is_known_as_remote(&self, mount_point: &Path) -> bool {
        self.by_normalized_path
            .get(&normalize_for_comparison(mount_point))
            .is_some_and(|mount| mount.is_known_as_remote)
    }

    pub(crate) fn find_remote_around(&self, path: &Path, start: &Path) -> Option<&Path> {
        let start = normalize_for_comparison(start);
        let mut mounts_around = path.ancestors().filter_map(|folder| {
            let folder = normalize_for_comparison(folder);
            self.by_normalized_path.get(&folder)
        });
        let found = mounts_around.find(|mount| is_remote_beyond(mount, &start))?;
        Some(&found.path)
    }

    pub(crate) fn hold_a_remote_one_beyond(&self, start: &Path) -> bool {
        let start = normalize_for_comparison(start);
        let mut mounts = self.by_normalized_path.values();
        mounts.any(|mount| is_remote_beyond(mount, &start))
    }

    pub(crate) fn has_mount_below(&self, folder: &Path) -> bool {
        let folder = normalize_for_comparison(folder);
        let below_folder = (Bound::Excluded(folder.as_path()), Bound::Unbounded);
        self.by_normalized_path
            .range::<Path, _>(below_folder)
            .next()
            .is_some_and(|(candidate, _)| candidate.starts_with(&folder))
    }
}

fn is_remote_beyond(mount: &Mount, normalized_start: &Path) -> bool {
    let holds_the_start = || normalized_start.starts_with(normalize_for_comparison(&mount.path));
    mount.is_known_as_remote && !holds_the_start()
}

#[cfg(test)]
mod tests;
