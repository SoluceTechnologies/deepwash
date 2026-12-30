use std::io;
use std::path::Path;
use std::slice;
use std::sync::Arc;
use std::time::SystemTime;

use super::candidate::Candidate;
use super::contents::read_contents;
use super::doubt::{Doubt, list_doubts_from_contents, list_known_doubts};
use super::folder_listing::list_folder;
use super::git::{GitAnswer, ask_git};
use super::judge::ProgramsReader;
use super::objection::{Objection, find_objection};
use super::open_cache::refuse_work_at_any_depth;
use super::place::Place;
use super::rule::{Marker, Surroundings, is_tagged_cache};
use super::rule_table::TAGGED_CACHE;
use crate::exec::read_other_programs;
use crate::model::{CancelToken, Filters, Item, Risk, Target};
use crate::platform::{DirEntryMeta, Kind, metadata};
use crate::safety::Guard;
use crate::scan::Walker;

pub struct ProjectGuard {
    pub extra_names: Vec<String>,
    pub recent_days: u32,
    pub filters: Filters,
    pub walker: Arc<Walker>,
    pub cancel: CancelToken,
}

impl Guard for ProjectGuard {
    fn still_ok(&self, item: &Item) -> Result<(), String> {
        self.check(item, &read_other_programs)
            .map_err(|objection| objection.to_string())
    }
}

impl ProjectGuard {
    pub(super) fn check(
        &self,
        item: &Item,
        read_programs: ProgramsReader,
    ) -> Result<(), Objection> {
        let Target::Path { path, root, .. } = &item.target else {
            return Err(Objection::NoMarker);
        };
        let folder = path.parent().ok_or(Objection::NoMarker)?;
        let place = Place::reach(folder, root).map_err(explain_unreadable)?;
        let candidate = self
            .examine(path, folder, &place)
            .map_err(explain_unreadable)?
            .ok_or(Objection::NoMarker)?;
        let is_only_tagged = matches!(candidate.rule.marker, Marker::CacheTagInside);
        if is_only_tagged {
            refuse_work_at_any_depth(path, &self.walker, &self.cancel)?;
        }
        let repository = place.destination.find_repository();
        for answer in ask_git(repository, slice::from_ref(&candidate), &self.cancel) {
            if let GitAnswer::Unknown(reason) = answer {
                return Err(Objection::GitSilent(reason));
            }
            if let Some(objection) = find_objection(&candidate, &answer) {
                return Err(objection);
            }
            self.refuse_what_changed(item, &candidate, &answer)?;
        }
        let programs = read_programs().ok_or(Objection::ProgramsUnknown)?;
        match programs.find_inside(&candidate.project) {
            Some(program) => Err(Objection::InUse(program.to_string())),
            None => Ok(()),
        }
    }

    fn examine(&self, path: &Path, folder: &Path, place: &Place) -> io::Result<Option<Candidate>> {
        let entry = DirEntryMeta {
            name: path.file_name().unwrap_or_default().to_os_string(),
            meta: metadata(path)?,
        };
        let listing = list_folder(folder)?;
        let surroundings = Surroundings {
            folder,
            listing: &listing,
            is_in_project: place.project.is_some(),
        };
        let rule = match surroundings.find_rule(&entry, &self.extra_names) {
            Some(rule) => rule,
            None if entry.meta.kind == Kind::Dir && is_tagged_cache(path, &list_folder(path)?) => {
                &TAGGED_CACHE
            }
            None => return Ok(None),
        };
        let path = path.to_path_buf();
        Ok(Some(Candidate::new(
            path, entry.meta, rule, &listing, place,
        )))
    }

    fn refuse_what_changed(
        &self,
        item: &Item,
        candidate: &Candidate,
        answer: &GitAnswer,
    ) -> Result<(), Objection> {
        let refuse_first = |doubts: Vec<Doubt>| match doubts.into_iter().next() {
            Some(doubt) => Err(Objection::Doubtful(doubt)),
            None => Ok(()),
        };
        let known_doubts = list_known_doubts(candidate, answer);
        if item.risk != Risk::Data {
            let mut doubts = known_doubts.iter();
            if let Some(doubt) = doubts.find(|doubt| doubt.is_about_unsaved_work()) {
                return Err(Objection::Doubtful(doubt.clone()));
            }
        }
        if item.preselected {
            refuse_first(known_doubts)?;
        } else if !self.filters.are_given() {
            return Ok(());
        }
        let contents = read_contents(candidate, &self.walker, &self.cancel);
        let now = SystemTime::now();
        let measured = &contents.measured;
        if !self.filters.accept(measured.size, measured.newest, now) {
            return Err(Objection::LeftOut);
        }
        if !item.preselected {
            return Ok(());
        }
        refuse_first(list_doubts_from_contents(&contents, now, self.recent_days))
    }
}

fn explain_unreadable(error: io::Error) -> Objection {
    Objection::Unreadable(error.to_string())
}
