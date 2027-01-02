use std::collections::BTreeMap;
use std::io;
use std::ops::Bound;
use std::path::{Path, PathBuf};

use super::system::{normalize_for_comparison, read_mounts};

mod mounted_there;

pub(crate) use mounted_there::MountedThere;

#[derive(Debug, Clone)]
pub(crate) struct Mount {
    pub path: PathBuf,
    pub is_known_as_remote: bool,
    pub is_automount: bool,
    pub shown: Option<ShownFolder>,
}

#[derive(Debug, Clone)]
pub(crate) struct ShownFolder {
    pub device: Vec<u8>,
    pub folder: PathBuf,
    pub is_a_top: bool,
}

#[cfg(test)]
impl From<PathBuf> for Mount {
    fn from(path: PathBuf) -> Self {
        Self::on_a_local_disk(path)
    }
}

#[cfg(test)]
impl Mount {
    pub fn on_a_server(path: impl Into<PathBuf>) -> Self {
        Self {
            is_known_as_remote: true,
            ..Self::on_a_local_disk(path)
        }
    }

    pub fn on_a_local_disk(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            is_known_as_remote: false,
            is_automount: false,
            shown: None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Mounts {
    by_normalized_path: BTreeMap<PathBuf, Mount>,
    mounts: Vec<Mount>,
}

impl Mounts {
    pub fn load() -> io::Result<Self> {
        Self::from_entries(read_mounts()?)
    }

    pub(crate) fn from_entries(entries: Vec<impl Into<Mount>>) -> io::Result<Self> {
        if entries.is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "the system returned an empty list of mounted filesystems",
            ));
        }
        let mounts: Vec<Mount> = entries.into_iter().map(Into::into).collect();
        let by_normalized_path = mounts
            .iter()
            .map(|mount| (normalize_for_comparison(&mount.path), mount.clone()))
            .collect();
        Ok(Self {
            by_normalized_path,
            mounts,
        })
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
        let mounts_around = path.ancestors().filter_map(|folder| {
            let folder = normalize_for_comparison(folder);
            self.by_normalized_path.get(&folder)
        });
        let mut may_never_answer = mounts_around.enumerate().filter(|(distance, mount)| {
            let has_done_its_work = mount.is_automount && *distance > 0;
            mount.is_known_as_remote && !has_done_its_work
        });
        let (_, found) = may_never_answer
            .find(|(_, mount)| !start.starts_with(normalize_for_comparison(&mount.path)))?;
        Some(&found.path)
    }

    pub(crate) fn is_automount_in_use(&self, path: &Path) -> bool {
        let mount = self.by_normalized_path.get(&normalize_for_comparison(path));
        mount.is_some_and(|mount| mount.is_automount) && self.has_mount_below(path)
    }

    pub(crate) fn hold_a_remote_one(&self) -> bool {
        let mut mounts = self.by_normalized_path.values();
        mounts.any(|mount| mount.is_known_as_remote)
    }

    pub(crate) fn has_mount_below(&self, folder: &Path) -> bool {
        self.find_below(folder).is_some()
    }

    pub(crate) fn find_below(&self, folder: &Path) -> Option<&Path> {
        let folder = normalize_for_comparison(folder);
        let below_folder = (Bound::Excluded(folder.as_path()), Bound::Unbounded);
        let mut mounts = self.by_normalized_path.range::<Path, _>(below_folder);
        let (candidate, mount) = mounts.next()?;
        candidate
            .starts_with(&folder)
            .then_some(mount.path.as_path())
    }
}

#[cfg(test)]
mod tests;
