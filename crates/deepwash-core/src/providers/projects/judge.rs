use std::sync::Mutex;
use std::sync::mpsc::{Receiver, Sender};
use std::time::SystemTime;

use super::candidate::Candidate;
use super::contents::read_contents;
use super::doubt::{Doubt, list_doubts_from_contents, list_doubts_from_use, list_known_doubts};
use super::git::ask_git;
use super::item::{describe, describe_doubts, identify};
use super::objection::{find_objection, find_objection_on_disk};
use super::place::Batch;
use crate::model::{CancelToken, ScanEvent};
use crate::platform::RunningPrograms;
use crate::scan::Walker;
use crate::scan::locking::lock;

pub struct Offered {
    candidate: Candidate,
    known_doubts: Vec<Doubt>,
}

pub struct Judge<'a> {
    pub walker: &'a Walker,
    pub cancel: &'a CancelToken,
    pub events: &'a Sender<ScanEvent>,
    pub batches: Mutex<Receiver<Batch>>,
    pub offered: Mutex<Vec<Offered>>,
}

impl Judge<'_> {
    pub fn judge_until_the_end(&self) {
        while let Some(batch) = self.wait_for_batch() {
            if !self.cancel.is_cancelled() {
                self.judge(batch);
            }
        }
    }

    fn wait_for_batch(&self) -> Option<Batch> {
        lock(&self.batches).recv().ok()
    }

    fn judge(&self, batch: Batch) {
        let answers = ask_git(batch.repository.as_deref(), &batch.candidates);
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
                lock(&self.offered).push(Offered {
                    candidate,
                    known_doubts,
                });
            }
        }
    }

    pub fn measure(&self, offered: &Offered, programs: Option<&RunningPrograms>, recent_days: u32) {
        let candidate = &offered.candidate;
        let contents = read_contents(candidate, self.walker, self.cancel);
        if self.cancel.is_cancelled() {
            return;
        }
        let mut doubts = list_doubts_from_contents(&contents, SystemTime::now(), recent_days);
        doubts.extend(list_doubts_from_use(candidate, programs));
        let _ = self.events.send(ScanEvent::Sized {
            id: identify(&candidate.path),
            size: contents.measured.size,
            last_used: contents.measured.newest,
            preselected: offered.known_doubts.is_empty() && doubts.is_empty(),
            added_details: describe_doubts(&doubts),
        });
    }
}
