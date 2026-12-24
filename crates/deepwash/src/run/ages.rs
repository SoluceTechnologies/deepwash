use std::time::SystemTime;

use deepwash_core::model::{CacheLimit, DockerKind, Item, Target};

use super::{EngineSummary, is_at};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Age {
    Known {
        last_used: SystemTime,
        now: SystemTime,
    },
    Unknown(&'static str),
}

const NEVER_READ: &str = "it is not known when they were last used";
const NOT_TOLD: &str = "the engine does not say when they were last used";
const NOT_STOPPED: &str = "a container that has not stopped has no such age";
const NO_CLOCK: &str = "the engine does not tell its time";
const TAKES_LATER_RECORDS: &str = "it also takes what is made after this scan";

impl Age {
    pub fn read(item: &Item, engines: &[EngineSummary]) -> Self {
        let Target::Docker {
            kind, cache_limit, ..
        } = &item.target
        else {
            return item
                .last_used
                .map_or(Self::Unknown(NEVER_READ), |last_used| {
                    let now = SystemTime::now();
                    Self::Known { last_used, now }
                });
        };
        if *cache_limit == Some(CacheLimit::EveryUnusedRecord) {
            return Self::Unknown(TAKES_LATER_RECORDS);
        }
        let Some(last_used) = item.last_used else {
            return Self::Unknown(if *kind == DockerKind::Container {
                NOT_STOPPED
            } else {
                NOT_TOLD
            });
        };
        let engine = engines.iter().find(|engine| is_at(item, engine));
        let time = engine.and_then(|engine| engine.time);
        time.map_or(Self::Unknown(NO_CLOCK), |now| Self::Known {
            last_used,
            now,
        })
    }
}
