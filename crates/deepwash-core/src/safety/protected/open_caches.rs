use std::path::{Path, PathBuf};

use super::profile_caches::{ProfileCaches, list_profile_caches};
use crate::safety::system::System;

#[derive(Debug)]
pub(in crate::safety) struct ExactSpellings(Vec<Vec<String>>);

impl ExactSpellings {
    pub fn read(system: System, spellings: &[PathBuf]) -> Self {
        let names = spellings.iter().map(|path| split_exactly(system, path));
        Self(names.collect::<Option<_>>().unwrap_or_default())
    }

    pub fn are_all(&self, accept: impl Fn(&[String]) -> bool) -> bool {
        !self.0.is_empty() && self.0.iter().all(|names| accept(names))
    }

    pub fn are_all_below(&self, folder: &[String]) -> bool {
        self.are_all(|names| names.len() > folder.len() && names.starts_with(folder))
    }
}

#[derive(Debug)]
pub(in crate::safety) struct OpenCaches {
    system: System,
    places: Vec<Vec<String>>,
    caches: Vec<&'static ProfileCaches>,
}

impl OpenCaches {
    pub fn of_row(system: System, row: &str) -> Self {
        let caches = list_profile_caches(system).iter();
        Self {
            system,
            places: Vec::new(),
            caches: caches.filter(|caches| caches.profiles == row).collect(),
        }
    }

    pub fn add_place(&mut self, place: &Path) {
        self.places.extend(split_exactly(self.system, place));
    }

    pub fn cover(&self, item: &ExactSpellings) -> bool {
        item.are_all(|names| {
            let mut places = self.places.iter();
            places.any(|place| {
                names
                    .strip_prefix(place.as_slice())
                    .is_some_and(|below| self.caches.iter().any(|caches| caches.covers(below)))
            })
        })
    }
}

pub(super) fn split_exactly(system: System, path: &Path) -> Option<Vec<String>> {
    path.to_str().map(|_| system.split_names(path))
}
