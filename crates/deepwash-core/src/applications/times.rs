use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::scan::locking::lock;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimeSpent {
    pub what: String,
    pub time: Duration,
}

#[derive(Default)]
pub(super) struct Times(Mutex<Vec<TimeSpent>>);

impl Times {
    pub fn measure<Answer>(&self, what: &str, work: impl FnOnce() -> Answer) -> Answer {
        let started = Instant::now();
        let answer = work();
        lock(&self.0).push(TimeSpent {
            what: what.into(),
            time: started.elapsed(),
        });
        answer
    }

    pub fn take(&self) -> Vec<TimeSpent> {
        std::mem::take(&mut lock(&self.0))
    }
}
