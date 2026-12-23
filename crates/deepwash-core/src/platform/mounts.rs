use std::collections::BTreeMap;
use std::io;
use std::ops::Bound;
use std::path::{Component, Path, PathBuf, Prefix};

use super::system::{normalize_for_comparison, read_mounts};

#[derive(Debug, Clone)]
pub(super) struct Mount {
    pub path: PathBuf,
    pub is_remote: bool,
}

#[derive(Debug, Clone)]
pub struct Mounts {
    by_normalized_path: BTreeMap<PathBuf, Mount>,
}

impl Mounts {
    pub fn load() -> io::Result<Self> {
        Self::from_entries(read_mounts()?)
    }

    pub(super) fn from_entries(entries: Vec<Mount>) -> io::Result<Self> {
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

    pub fn is_remote(&self, path: &Path) -> bool {
        let path = normalize_for_comparison(path);
        is_network_share(&path)
            || path
                .ancestors()
                .find_map(|folder| self.by_normalized_path.get(folder))
                .is_some_and(|mount| mount.is_remote)
    }
}

fn is_network_share(path: &Path) -> bool {
    matches!(
        path.components().next(),
        Some(Component::Prefix(prefix)) if matches!(prefix.kind(), Prefix::UNC(..))
    )
}

#[cfg(test)]
mod tests;
