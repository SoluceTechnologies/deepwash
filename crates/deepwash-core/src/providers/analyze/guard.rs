use std::sync::Arc;

use super::Marked;
use crate::exec::read_other_programs;
use crate::model::{CancelToken, Item, Method, Target};
use crate::platform::RunningPrograms;
use crate::providers::projects::refuse_unsaved_work;
use crate::safety::Guard;
use crate::scan::Walker;

const NOT_SELECTED: &str = "it is not what you selected. Select it again";
const CHANGED: &str = "it changed since you saw it. Read the folders again, and look at it";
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
        self.check(item, &read_other_programs)
    }
}

impl AnalyzeGuard {
    pub(super) fn check(
        &self,
        item: &Item,
        read_programs: &dyn Fn() -> Option<RunningPrograms>,
    ) -> Result<(), String> {
        let mark = self.find_mark(item).ok_or(NOT_SELECTED)?;
        let found = self.walker.look_at(&mark.path, &self.cancel);
        self.refuse_when_stopped()?;
        let found = found.map_err(|error| format!("it could not be looked at again: {error}"))?;
        let latest = Marked::describe(&mark.path, &found);
        if !latest.is_ok_and(|latest| mark.is_unchanged(&latest)) {
            return Err(CHANGED.into());
        }
        let programs = read_programs().ok_or(PROGRAMS_UNKNOWN)?;
        if let Some(program) = programs.find_inside(&mark.path) {
            return Err(format!("{program} runs in it. Close it, then try again"));
        }
        let unsaved = refuse_unsaved_work(&mark.path, &self.walker, &self.cancel);
        self.refuse_when_stopped()?;
        unsaved.map_err(|work| work.to_string())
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
