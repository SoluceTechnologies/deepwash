use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::platform::system::normalize_for_comparison;

pub(super) fn list_places(
    working_folder: Option<&Path>,
    file: Option<&Path>,
    resolve: &mut impl FnMut(&Path) -> Option<PathBuf>,
) -> Vec<PathBuf> {
    let mut places = Vec::new();
    for given in [working_folder, file].into_iter().flatten() {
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
