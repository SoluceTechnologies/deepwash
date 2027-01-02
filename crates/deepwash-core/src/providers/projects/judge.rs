use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Mutex, OnceLock};
use std::time::SystemTime;

use super::candidate::Candidate;
use super::contents::read_contents;
use super::doubt::{Doubt, list_doubts_from_contents, list_doubts_from_use, list_known_doubts};
use super::git::ask_git;
use super::item::describe;
use super::objection::{Objection, find_objection, find_objection_on_disk};
use super::pending_item::PendingItem;
use super::place::Batch;
use crate::model::{CancelToken, ScanEvent};
use crate::platform::RunningPrograms;
use crate::providers::folder_reasons::identify;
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
        let mounts = self.walker.mounts();
        let mut candidates = batch.candidates;
        candidates.retain(|candidate| {
            let objection = find_objection_on_disk(candidate, mounts);
            if objection.is_some() {
                self.announce(candidate, objection.as_ref(), &[]);
            }
            objection.is_none()
        });
        if candidates.is_empty() {
            return;
        }
        let answers = ask_git(
            batch.repository.as_deref(),
            &candidates,
            mounts,
            self.cancel,
        );
        if self.cancel.is_cancelled() {
            return;
        }
        for (candidate, answer) in candidates.into_iter().zip(answers) {
            let objection = find_objection(&candidate, &answer);
            let known_doubts = match objection {
                Some(_) => Vec::new(),
                None => list_known_doubts(&candidate, &answer),
            };
            self.announce(&candidate, objection.as_ref(), &known_doubts);
            if objection.is_none() {
                let _ = offered.send(Offered {
                    candidate,
                    known_doubts,
                });
            }
        }
    }

    fn announce(
        &self,
        candidate: &Candidate,
        objection: Option<&Objection>,
        known_doubts: &[Doubt],
    ) {
        let item = describe(candidate, objection, known_doubts);
        let _ = self.events.send(ScanEvent::Item(item));
    }

    fn measure(&self, offered: &Offered) {
        let candidate = &offered.candidate;
        let contents = read_contents(candidate, self.walker, self.cancel);
        if self.cancel.is_cancelled() {
            return;
        }
        let now = SystemTime::now();
        let mut doubts = list_doubts_from_contents(&contents, now, self.recent_days);
        doubts.extend(list_doubts_from_use(candidate, self.find_programs()));
        candidate.announce_after_its_project(PendingItem {
            id: identify(&candidate.path),
            shown_project: candidate.project.clone(),
            size: contents.measured.size,
            last_used: contents.measured.newest,
            has_known_doubts: !offered.known_doubts.is_empty(),
            doubts,
            recent_days: self.recent_days,
            events: self.events.clone(),
            cancel: self.cancel.clone(),
        });
    }
}

fn wait_for_next<T>(queue: &Mutex<Receiver<T>>) -> Option<T> {
    lock(queue).recv().ok()
}
