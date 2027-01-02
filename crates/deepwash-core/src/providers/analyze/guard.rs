use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::Marked;
use crate::exec::read_other_programs;
use crate::model::{CancelToken, Item, Method, Target};
use crate::platform::{Kind, RunningPrograms, WaitingProgram, metadata};
use crate::providers::projects::refuse_unsaved_work;
use crate::safety::{Guard, SecondLook};
use crate::scan::Walker;

const NOT_SELECTED: &str = "it is not what you selected. Select it again";
const CHANGED: &str = "it changed since you saw it. Read the folders again, and look at it";
const GIT: [&str; 2] = ["git", "git.exe"];
const STOPPED: &str = "the run was stopped before this could be checked";
const PROGRAMS_UNKNOWN: &str =
    "the running programs could not be listed, so one of them may use it. Try again";

#[derive(Clone)]
pub struct AnalyzeGuard {
    pub marked: Arc<[Marked]>,
    pub walker: Arc<Walker>,
    pub cancel: CancelToken,
}

impl Guard for AnalyzeGuard {
    fn still_ok(&self, item: &Item) -> Result<(), String> {
        self.find_repositories(item).map(|_| ())
    }

    fn look_where_it_arrived(&self, item: &Item, place: &Path) -> SecondLook {
        let arrived = self.walker.look_at(place, &self.cancel).ok();
        let arrived = arrived.and_then(|found| Marked::describe(place, &found).ok());
        match self.find_mark(item).zip(arrived) {
            Some((mark, arrived)) if mark.has_arrived_unchanged(&arrived) => SecondLook::AsBefore,
            Some(_) => SecondLook::Changed,
            None if is_hidden_by_macos(place) => SecondLook::AsBefore,
            None => SecondLook::NotPossible,
        }
    }
}

impl AnalyzeGuard {
    pub fn find_repositories(&self, item: &Item) -> Result<Vec<PathBuf>, String> {
        self.check(item, &read_other_programs)
    }

    pub(super) fn check(
        &self,
        item: &Item,
        read_programs: &dyn Fn() -> Option<RunningPrograms>,
    ) -> Result<Vec<PathBuf>, String> {
        let mark = self.find_mark(item).ok_or(NOT_SELECTED)?;
        metadata(&mark.path).map_err(say_not_found_again)?;
        let unsaved = refuse_unsaved_work(&mark.path, &self.walker, &self.cancel);
        self.refuse_when_stopped()?;
        let repositories = unsaved.map_err(|work| work.to_string())?;
        let programs = read_programs().ok_or(PROGRAMS_UNKNOWN)?;
        if let Some(program) = programs.find_inside(&mark.path) {
            return Err(say_who_runs_in_it(program));
        }
        if let Some(waiting) = programs.find_waiting_inside(&mark.path) {
            return Err(say_who_waits_in_it(&waiting));
        }
        let found = self.walker.look_at(&mark.path, &self.cancel);
        self.refuse_when_stopped()?;
        let found = found.map_err(say_not_found_again)?;
        let latest = Marked::describe(&mark.path, &found);
        if !latest.is_ok_and(|latest| mark.is_unchanged(&latest)) {
            return Err(CHANGED.into());
        }
        Ok(repositories)
    }

    fn find_mark(&self, item: &Item) -> Option<&Marked> {
        let Target::Path {
            path,
            identity,
            method: Method::Trash,
            ..
        } = &item.target
        else {
            return None;
        };
        let mark = self.marked.iter().find(|mark| mark.path == *path)?;
        let is_what_was_shown = mark.shown.identity == *identity
            && mark.size == item.size
            && mark.newest == item.last_used;
        is_what_was_shown.then_some(mark)
    }

    fn refuse_when_stopped(&self) -> Result<(), String> {
        if self.cancel.is_cancelled() {
            return Err(STOPPED.into());
        }
        Ok(())
    }
}

fn say_not_found_again(error: io::Error) -> String {
    format!("it could not be looked at again: {error}")
}

fn is_hidden_by_macos(place: &Path) -> bool {
    let is_denied = |error: io::Error| error.kind() == io::ErrorKind::PermissionDenied;
    cfg!(target_os = "macos")
        && match metadata(place) {
            Ok(found) => found.kind == Kind::Dir && fs::read_dir(place).is_err_and(is_denied),
            Err(error) => is_denied(error),
        }
}

fn say_who_waits_in_it(waiting: &WaitingProgram) -> String {
    let name = waiting.name;
    if waiting.works_there {
        return format!(
            "{name} works in it, and Deepwash runs from there. Go to another folder first, and start Deepwash again"
        );
    }
    format!(
        "{name} was started from a file in it, and runs until Deepwash ends. Use your file manager for it"
    )
}

fn say_who_runs_in_it(program: &str) -> String {
    if GIT.iter().any(|name| program.eq_ignore_ascii_case(name)) {
        return format!(
            "{program} runs in it, and may tidy up after a commit. Try again in a moment"
        );
    }
    format!("{program} runs in it. Close it, then try again")
}
