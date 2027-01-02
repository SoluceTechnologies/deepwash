use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[cfg(not(target_os = "linux"))]
use super::without_mounts::DevicePlace;
#[cfg(target_os = "linux")]
use crate::platform::linux::DevicePlace;
use crate::platform::system::normalize_for_comparison;

#[derive(Default)]
pub(super) struct Places {
    pub normalized: Vec<PathBuf>,
    pub on_device: Option<DevicePlace>,
}

impl Places {
    pub fn hold(&self, other: &Self) -> bool {
        let mut others = other.normalized.iter();
        let holds_by_path = others.any(|other| {
            let mut folders = self.normalized.iter();
            folders.any(|folder| other.starts_with(folder))
        });
        let on_devices = self.on_device.as_ref().zip(other.on_device.as_ref());
        holds_by_path || on_devices.is_some_and(|(folder, other)| folder.holds(other))
    }
}

pub(super) fn list_places(
    given: Option<&Path>,
    resolve: &mut impl FnMut(&Path) -> Option<PathBuf>,
) -> Vec<PathBuf> {
    let mut places = Vec::new();
    if let Some(given) = given {
        places.push(normalize_for_comparison(given));
        if let Some(real) = resolve(given) {
            places.push(normalize_for_comparison(&real));
        }
    }
    places
}

pub(super) fn resolve_once(
    known_paths: &mut HashMap<PathBuf, Option<PathBuf>>,
    path: &Path,
    resolve: impl FnOnce(&Path) -> Option<PathBuf>,
) -> Option<PathBuf> {
    let real_path = known_paths
        .entry(path.to_path_buf())
        .or_insert_with(|| resolve(path));
    real_path.clone()
}

#[cfg(test)]
mod tests;
