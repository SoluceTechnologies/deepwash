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
use crate::providers::folder_reasons::Reason;
use crate::safety::Guard;
use crate::scan::Walker;

#[derive(Clone)]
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
        let place = Place::reach(folder, root, self.walker.mounts()).map_err(explain_unreadable)?;
        let candidate = self
            .examine(path, folder, &place)
            .map_err(explain_unreadable)?
            .ok_or(Objection::NoMarker)?;
        let is_only_tagged = matches!(candidate.rule.marker, Marker::CacheTagInside);
        if is_only_tagged {
            let refusal = refuse_work_at_any_depth(path, &self.walker, &self.cancel);
            self.refuse_when_stopped()?;
            refusal?;
        }
        let repository = place.destination.find_repository();
        let answers = ask_git(
            repository,
            slice::from_ref(&candidate),
            self.walker.mounts(),
            &self.cancel,
        );
        self.refuse_when_stopped()?;
        for answer in answers {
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

    fn refuse_when_stopped(&self) -> Result<(), Objection> {
        if self.cancel.is_cancelled() {
            return Err(Objection::Stopped);
        }
        Ok(())
    }

    fn examine(&self, path: &Path, folder: &Path, place: &Place) -> io::Result<Option<Candidate>> {
        let entry = DirEntryMeta {
            name: path.file_name().unwrap_or_default().to_os_string(),
            meta: metadata(path)?,
        };
        let listing = list_folder(folder, self.walker.mounts())?;
        let surroundings = Surroundings {
            folder,
            listing: &listing,
            is_in_project: place.project.is_some(),
        };
        let rule = match surroundings.find_rule(&entry, &self.extra_names) {
            Some(rule) => rule,
            None if entry.meta.kind == Kind::Dir
                && is_tagged_cache(path, &list_folder(path, self.walker.mounts())?) =>
            {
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
        let was_shown_as_data = item.risk == Risk::Data;
        let mut doubts = list_known_doubts(candidate, answer);
        if !item.preselected && was_shown_as_data && !self.filters.are_given() {
            return Ok(());
        }
        let contents = read_contents(candidate, &self.walker, &self.cancel);
        self.refuse_when_stopped()?;
        let now = SystemTime::now();
        doubts.extend(list_doubts_from_contents(&contents, now, self.recent_days));
        doubts.retain(|doubt| {
            item.preselected || !was_shown_as_data && doubt.is_about_unsaved_work()
        });
        if let Some(weightiest) = doubts.into_iter().rev().max_by_key(Doubt::weigh) {
            return Err(Objection::Doubtful(weightiest));
        }
        let measured = &contents.measured;
        if !self.filters.accept(measured.size, measured.newest, now) {
            return Err(Objection::LeftOut);
        }
        Ok(())
    }
}

fn explain_unreadable(error: io::Error) -> Objection {
    Objection::Unreadable(error.to_string())
}
