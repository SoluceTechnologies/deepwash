use std::collections::HashSet;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use super::candidate::Candidate;
use super::installed_software::{
    is_agent_folder, is_environment, is_installed_software, may_hold_projects,
};
use super::open_cache::{OpenCache, holds_work};
use super::place::Place;
use super::rule::{Surroundings, is_tagged_cache};
use super::rule_table::TAGGED_CACHE;
use crate::model::FileIdentity;
use crate::platform::{DirEntryMeta, Kind, Meta, metadata};
use crate::scan::NextFolders;
use crate::scan::locking::lock;

pub struct Survey<'a> {
    home: &'a Path,
    roots: Vec<PathBuf>,
    extra_names: &'a [String],
    seen: Mutex<HashSet<FileIdentity>>,
}

impl<'a> Survey<'a> {
    pub fn new(home: &'a Path, roots: Vec<PathBuf>, extra_names: &'a [String]) -> Self {
        Self {
            home,
            roots,
            extra_names,
            seen: Mutex::default(),
        }
    }

    pub fn visit(
        &self,
        folder: &Path,
        listing: &[DirEntryMeta],
        outside: &Place,
    ) -> NextFolders<Place> {
        let mut place = outside.enter(folder, listing);
        if self.home.starts_with(folder) {
            place.open_project = None;
        }
        if let Some(cache) = &place.destination.cache {
            if holds_work(folder, listing) {
                cache.keep();
            }
            place.is_only_checked |= cache.is_only_checked(folder);
        }
        if !place.is_only_checked && self.may_be_a_cache(folder, listing) {
            self.open_cache(folder, outside, &mut place);
        }
        let is_only_checked = place.is_only_checked || is_environment(listing);
        let is_of_an_agent = folder.file_name().is_some_and(is_agent_folder);
        if let Some(project) = &place.open_project
            && !is_only_checked
            && !is_of_an_agent
        {
            project.look_at(listing);
        }
        let names = if is_only_checked {
            let names = list_subfolders(listing).map(|entry| &entry.name);
            names
                .filter(|name| check_only(&place, folder.join(name)))
                .cloned()
                .collect()
        } else {
            self.search(folder, listing, &place)
        };
        NextFolders {
            names,
            context: place,
        }
    }

    fn search(&self, folder: &Path, listing: &[DirEntryMeta], place: &Place) -> Vec<OsString> {
        let surroundings = Surroundings {
            folder,
            listing,
            is_in_project: place.project.is_some(),
        };
        let mut names = Vec::new();
        for entry in list_subfolders(listing) {
            let path = folder.join(&entry.name);
            let is_searched = if is_installed_software(self.home, folder, &entry.name) {
                false
            } else if let Some(rule) = surroundings.find_rule(entry, self.extra_names) {
                if !entry.meta.was_asked() || self.is_new(&entry.meta) {
                    let meta = entry.meta.clone();
                    let candidate = Candidate::new(path.clone(), meta, rule, listing, place);
                    place.destination.receive(candidate);
                }
                false
            } else {
                may_hold_projects(&entry.name)
            };
            if is_searched || check_only(place, path) {
                names.push(entry.name.clone());
            }
        }
        names
    }

    fn open_cache(&self, folder: &Path, outside: &Place, place: &mut Place) {
        let Ok(meta) = metadata(folder) else {
            return;
        };
        if self.is_new(&meta) {
            let path = folder.to_path_buf();
            let candidate = Candidate::new(path, meta, &TAGGED_CACHE, &[], outside);
            let around = outside.destination.clone();
            place.open_project = None;
            place.destination.cache = Some(OpenCache::new(candidate, around));
        }
    }

    fn may_be_a_cache(&self, folder: &Path, listing: &[DirEntryMeta]) -> bool {
        let mut starts = self.roots.iter().map(PathBuf::as_path).chain([self.home]);
        !holds_work(folder, listing)
            && is_tagged_cache(folder, listing)
            && !starts.any(|start| start.starts_with(folder))
    }

    fn is_new(&self, meta: &Meta) -> bool {
        lock(&self.seen).insert(meta.identity)
    }
}

fn list_subfolders(listing: &[DirEntryMeta]) -> impl Iterator<Item = &DirEntryMeta> {
    let entries = listing.iter();
    entries.filter(|entry| entry.meta.kind == Kind::Dir || !entry.meta.was_asked())
}

fn check_only(place: &Place, folder: PathBuf) -> bool {
    let cache = place.destination.cache.as_ref();
    let Some(cache) = cache.filter(|cache| !cache.is_kept()) else {
        return false;
    };
    if !place.is_only_checked {
        cache.check_only(folder);
    }
    true
}
