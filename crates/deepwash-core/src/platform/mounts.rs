use std::collections::BTreeMap;
use std::io;
use std::ops::Bound;
use std::path::{Path, PathBuf};

use super::system::{normalize_for_comparison, read_mounts};

mod mounted_there;

pub(crate) use mounted_there::MountedThere;

#[derive(Debug, Clone)]
pub struct Mount {
    pub point: PathBuf,
    pub shown: Option<ShownFolder>,
}

#[derive(Debug, Clone)]
pub struct ShownFolder {
    pub device: Vec<u8>,
    pub folder: PathBuf,
    pub is_a_top: bool,
}

impl From<PathBuf> for Mount {
    fn from(point: PathBuf) -> Self {
        Self { point, shown: None }
    }
}

#[derive(Debug, Clone)]
pub struct Mounts {
    by_normalized_path: BTreeMap<PathBuf, PathBuf>,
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
        let points = mounts.iter().map(|mount| mount.point.clone());
        Ok(Self {
            by_normalized_path: points
                .map(|point| (normalize_for_comparison(&point), point))
                .collect(),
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
        candidate.starts_with(&path).then_some(mount.as_path())
    }

    pub(crate) fn is_mount_point(&self, path: &Path) -> bool {
        self.by_normalized_path
            .contains_key(&normalize_for_comparison(path))
    }

    pub(crate) fn has_mount_below(&self, folder: &Path) -> bool {
        self.find_below(folder).is_some()
    }

    pub(crate) fn find_below(&self, folder: &Path) -> Option<&Path> {
        let folder = normalize_for_comparison(folder);
        let below_folder = (Bound::Excluded(folder.as_path()), Bound::Unbounded);
        let mut mounts = self.by_normalized_path.range::<Path, _>(below_folder);
        let (candidate, mount) = mounts.next()?;
        candidate.starts_with(&folder).then_some(mount.as_path())
    }
}

#[cfg(test)]
mod tests;
