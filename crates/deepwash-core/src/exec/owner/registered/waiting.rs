use std::collections::HashSet;
use std::time::Duration;

const LONGEST_END_ONCE_GONE: Duration = Duration::from_secs(10);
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
            let has_ended = !look.is_open || look.must_stop || waited_enough;
            return has_ended.then_some(Ending::Gone);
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
    members: HashSet<u32>,
    others: HashSet<u32>,
}

impl Family {
    pub fn new(first: u32, running_before: impl IntoIterator<Item = u32>) -> Self {
        let mut others: HashSet<u32> = running_before.into_iter().collect();
        others.remove(&first);
        Self {
            members: HashSet::from([first]),
            others,
        }
    }

    pub fn has_a_running_member(&mut self, running: &[(u32, Option<u32>)]) -> bool {
        loop {
            let known = self.members.len();
            for (program, parent) in running {
                let is_a_child = parent.is_some_and(|parent| self.members.contains(&parent));
                if is_a_child && !self.others.contains(program) {
                    self.members.insert(*program);
                }
            }
            if self.members.len() == known {
                break;
            }
        }
        let mut running = running.iter();
        running.any(|(program, _)| self.members.contains(program))
    }
}
