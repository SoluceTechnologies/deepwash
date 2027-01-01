use std::time::{Duration, Instant};

use super::snapshot::Missing;

pub(super) struct Kept<Value> {
    lifetime: Duration,
    last: Option<Reading<Value>>,
}

struct Reading<Value> {
    at: Instant,
    value: Value,
    missing: Vec<Missing>,
}

impl<Value: Clone> Kept<Value> {
    pub fn new(lifetime: Duration) -> Self {
        Self {
            lifetime,
            last: None,
        }
    }

    pub fn read(
        &mut self,
        now: Instant,
        missing: &mut Vec<Missing>,
        read: impl FnOnce(&mut Vec<Missing>) -> Value,
    ) -> Value {
        let lifetime = self.lifetime;
        let is_fresh = |last: &Reading<Value>| now.saturating_duration_since(last.at) < lifetime;
        let reading = self.last.take().filter(is_fresh).unwrap_or_else(|| {
            let mut missing = Vec::new();
            Reading {
                at: now,
                value: read(&mut missing),
                missing,
            }
        });
        missing.extend(reading.missing.iter().cloned());
        self.last.insert(reading).value.clone()
    }
}
