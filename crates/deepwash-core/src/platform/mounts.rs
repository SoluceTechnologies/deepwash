use std::collections::BTreeMap;
use std::io;
use std::ops::Bound;
use std::path::{Path, PathBuf};

use super::system::{normalize_for_comparison, read_mounts};

#[derive(Debug, Clone)]
pub struct Mounts {
    by_normalized_path: BTreeMap<PathBuf, PathBuf>,
}

impl Mounts {
    pub fn load() -> io::Result<Self> {
        Self::from_entries(read_mounts()?)
    }

    pub(crate) fn from_entries(entries: Vec<PathBuf>) -> io::Result<Self> {
        if entries.is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "the system returned an empty list of mounted filesystems",
            ));
        }
        let by_normalized_path = entries
            .into_iter()
            .map(|mount| (normalize_for_comparison(&mount), mount))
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
        candidate.starts_with(&path).then_some(mount.as_path())
    }

    pub(crate) fn is_mount_point(&self, path: &Path) -> bool {
        self.by_normalized_path
            .contains_key(&normalize_for_comparison(path))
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

#[cfg(test)]
mod tests;
