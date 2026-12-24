use std::num::NonZeroU64;
use std::time::{Duration, SystemTime};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CacheLimit {
    UnusedSince {
        moment: SystemTime,
        shown_age: Duration,
    },
    EveryUnusedRecord,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CacheAge {
    EveryAge,
    SecondsOrMore(NonZeroU64),
}

impl CacheLimit {
    pub fn allows(self, age: CacheAge) -> bool {
        match (self, age) {
            (Self::EveryUnusedRecord, _) => true,
            (Self::UnusedSince { .. }, CacheAge::EveryAge) => false,
            (Self::UnusedSince { shown_age, .. }, CacheAge::SecondsOrMore(seconds)) => {
                Duration::from_secs(seconds.get()) >= shown_age
            }
        }
    }

    pub fn count_age(self, now: SystemTime) -> Option<CacheAge> {
        match self {
            Self::EveryUnusedRecord => Some(CacheAge::EveryAge),
            Self::UnusedSince { moment, shown_age } => {
                let age = now.duration_since(moment).ok()?;
                if age < shown_age {
                    return None;
                }
                NonZeroU64::new(round_up_to_seconds(age)).map(CacheAge::SecondsOrMore)
            }
        }
    }
}

fn round_up_to_seconds(age: Duration) -> u64 {
    let started_second = u64::from(age.subsec_nanos() > 0);
    age.as_secs().saturating_add(started_second)
}

#[cfg(test)]
mod tests;
