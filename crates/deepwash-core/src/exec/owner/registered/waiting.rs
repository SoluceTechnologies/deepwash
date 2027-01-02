use std::collections::HashMap;
use std::time::Duration;

use crate::platform::RunningProgram;

const LONGEST_END_ONCE_GONE: Duration = Duration::from_secs(10);
const NOT_KNOWN: u64 = 0;
const LONGEST_SILENCE: Duration = Duration::from_secs(3);

#[derive(Debug, Clone, Copy)]
pub(in crate::exec::owner) struct Look {
    pub is_registered: Option<bool>,
    pub is_open: bool,
    pub must_stop: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::exec::owner) enum Ending {
    Gone,
    StillInstalled,
    StillOpen,
    NotKnown,
    TooLong,
}

pub(in crate::exec::owner) struct Waiting {
    limit: Duration,
    gone_since: Option<Duration>,
    closed_since: Option<Duration>,
}

impl Waiting {
    pub fn new(limit: Duration) -> Self {
        Self {
            limit,
            gone_since: None,
            closed_since: None,
        }
    }

    pub fn find_ending(&mut self, now: Duration, look: Look) -> Option<Ending> {
        if look.is_registered == Some(false) {
            let since = *self.gone_since.get_or_insert(now);
            let waited_enough = now - since >= LONGEST_END_ONCE_GONE;
            if look.is_open && look.must_stop {
                return Some(Ending::StillOpen);
            }
            return (!look.is_open || waited_enough).then_some(Ending::Gone);
        }
        self.gone_since = None;
        if look.is_open {
            self.closed_since = None;
        } else {
            let since = *self.closed_since.get_or_insert(now);
            let is_over = now - since >= LONGEST_SILENCE;
            return is_over.then_some(match look.is_registered {
                Some(_) => Ending::StillInstalled,
                None => Ending::NotKnown,
            });
        }
        if look.must_stop {
            return Some(Ending::StillOpen);
        }
        (now >= self.limit).then_some(Ending::TooLong)
    }
}

pub(in crate::exec::owner) struct Family {
    first: u32,
    members: HashMap<u32, u64>,
}

impl Family {
    pub fn new(first: u32, started_after: u64) -> Self {
        Self {
            first,
            members: HashMap::from([(first, started_after)]),
        }
    }

    pub fn has_a_running_child(&mut self, running: &[RunningProgram]) -> bool {
        loop {
            let known = self.members.len();
            for program in running {
                let parent = program.parent.and_then(|parent| self.members.get(&parent));
                let is_a_child = parent.is_some_and(|parent| {
                    program.started == NOT_KNOWN || program.started >= *parent
                });
                if is_a_child && program.id != self.first {
                    self.members.entry(program.id).or_insert(program.started);
                }
            }
            if self.members.len() == known {
                break;
            }
        }
        let is_a_member = |program: &RunningProgram| {
            program.id != self.first && self.members.get(&program.id) == Some(&program.started)
        };
        running.iter().any(is_a_member)
    }
}
