use std::collections::HashSet;
use std::path::Path;
use std::sync::Mutex;
use std::sync::mpsc::Sender;

use super::candidate::Candidate;
use super::installed_software::{is_environment, is_installed_software, may_hold_projects};
use super::place::{Batch, Place, is_repository};
use super::rule::{Rule, Surroundings, is_tagged_cache};
use super::rule_table::TAGGED_CACHE;
use crate::model::FileIdentity;
use crate::platform::{DirEntryMeta, Kind, Meta, metadata};
use crate::scan::NextFolders;
use crate::scan::locking::lock;

pub struct Survey<'a> {
    home: &'a Path,
    extra_names: &'a [String],
    batches: Sender<Batch>,
    seen: Mutex<HashSet<FileIdentity>>,
}

impl<'a> Survey<'a> {
    pub fn new(home: &'a Path, extra_names: &'a [String], batches: Sender<Batch>) -> Self {
        Self {
            home,
            extra_names,
            batches,
            seen: Mutex::default(),
        }
    }

    pub fn visit(
        &self,
        folder: &Path,
        listing: &[DirEntryMeta],
        outside: &Place,
    ) -> NextFolders<Place> {
        let mut next = NextFolders {
            names: Vec::new(),
            context: outside.enter(folder, listing, &self.batches),
        };
        if *folder != *outside.root && !is_repository(listing) && is_tagged_cache(folder, listing) {
            if let Ok(meta) = metadata(folder) {
                self.report(folder, meta, &TAGGED_CACHE, &[], outside);
            }
            return next;
        }
        if is_environment(listing) {
            return next;
        }
        let surroundings = Surroundings {
            folder,
            listing,
            is_in_project: next.context.project.is_some(),
        };
        for entry in listing.iter().filter(|entry| entry.meta.kind == Kind::Dir) {
            if is_installed_software(self.home, folder, &entry.name) {
                continue;
            }
            if let Some(rule) = surroundings.find_rule(entry, self.extra_names) {
                let path = folder.join(&entry.name);
                self.report(&path, entry.meta.clone(), rule, listing, &next.context);
            } else if may_hold_projects(&entry.name) {
                next.names.push(entry.name.clone());
            }
        }
        next
    }

    fn report(
        &self,
        path: &Path,
        meta: Meta,
        rule: &'static Rule,
        listing_beside: &[DirEntryMeta],
        place: &Place,
    ) {
        if !lock(&self.seen).insert(meta.identity) {
            return;
        }
        let candidate = Candidate::new(
            path.to_path_buf(),
            meta,
            rule,
            listing_beside,
            place.root.clone(),
            place.project.clone(),
        );
        match &place.repository {
            Some(repository) => repository.add(candidate),
            None => {
                let _ = self.batches.send(Batch {
                    repository: None,
                    candidates: vec![candidate],
                });
            }
        }
    }
}
