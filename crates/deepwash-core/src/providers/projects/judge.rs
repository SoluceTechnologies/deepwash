use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Mutex, OnceLock};
use std::time::SystemTime;

use super::candidate::Candidate;
use super::contents::read_contents;
use super::doubt::{
    Doubt, list_doubts_from_contents, list_doubts_from_project, list_doubts_from_use,
    list_known_doubts,
};
use super::git::ask_git;
use super::item::{describe, describe_doubts, identify};
use super::objection::{find_objection, find_objection_on_disk};
use super::place::Batch;
use crate::model::{CancelToken, ScanEvent};
use crate::platform::RunningPrograms;
use crate::scan::Walker;
use crate::scan::locking::lock;

pub type ProgramsReader<'a> = &'a (dyn Fn() -> Option<RunningPrograms> + Sync);

pub struct Offered {
    candidate: Candidate,
    known_doubts: Vec<Doubt>,
}

pub struct Judge<'a> {
    pub walker: &'a Walker,
    pub cancel: &'a CancelToken,
    pub events: &'a Sender<ScanEvent>,
    pub recent_days: u32,
    pub read_programs: ProgramsReader<'a>,
    pub programs: OnceLock<Option<RunningPrograms>>,
    pub batches: Mutex<Receiver<Batch>>,
    pub offered: Mutex<Receiver<Offered>>,
}

impl Judge<'_> {
    pub fn judge_until_the_end(&self, offered: &Sender<Offered>) {
        while let Some(batch) = wait_for_next(&self.batches) {
            if !self.cancel.is_cancelled() {
                self.judge(batch, offered);
            }
        }
    }

    pub fn measure_until_the_end(&self) {
        while let Some(offered) = wait_for_next(&self.offered) {
            if !self.cancel.is_cancelled() {
                self.measure(&offered);
            }
        }
    }

    pub fn find_programs(&self) -> Option<&RunningPrograms> {
        self.programs.get_or_init(self.read_programs).as_ref()
    }

    fn judge(&self, batch: Batch, offered: &Sender<Offered>) {
        let answers = ask_git(batch.repository.as_deref(), &batch.candidates, self.cancel);
        if self.cancel.is_cancelled() {
            return;
        }
        for (candidate, answer) in batch.candidates.into_iter().zip(answers) {
            let objection = find_objection_on_disk(&candidate, self.walker.mounts())
                .or_else(|| find_objection(&candidate, &answer));
            let known_doubts = match objection {
                Some(_) => Vec::new(),
                None => list_known_doubts(&candidate, &answer),
            };
            let item = describe(&candidate, objection.as_ref(), &known_doubts);
            let _ = self.events.send(ScanEvent::Item(item));
            if objection.is_none() {
                let _ = offered.send(Offered {
                    candidate,
                    known_doubts,
                });
            }
        }
    }

    fn measure(&self, offered: &Offered) {
        let candidate = &offered.candidate;
        let contents = read_contents(candidate, self.walker, self.cancel);
        if self.cancel.is_cancelled() {
            return;
        }
        let activity = candidate.wait_for_project_activity();
        let now = SystemTime::now();
        let mut doubts = list_doubts_from_contents(&contents, now, self.recent_days);
        doubts.extend(list_doubts_from_project(activity, now, self.recent_days));
        doubts.extend(list_doubts_from_use(candidate, self.find_programs()));
        let _ = self.events.send(ScanEvent::Sized {
            id: identify(&candidate.path),
            size: contents.measured.size,
            last_used: contents.measured.newest,
            preselected: offered.known_doubts.is_empty() && doubts.is_empty(),
            added_details: describe_doubts(&doubts),
        });
    }
}

fn wait_for_next<T>(queue: &Mutex<Receiver<T>>) -> Option<T> {
    lock(queue).recv().ok()
}
