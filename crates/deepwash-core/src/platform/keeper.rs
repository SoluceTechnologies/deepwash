use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub struct Keeper<Value> {
    last: HashMap<PathBuf, Reading<Value>>,
}

struct Reading<Value> {
    at: Instant,
    lifetime: Duration,
    value: Value,
}

impl<Value> Default for Keeper<Value> {
    fn default() -> Self {
        let last = HashMap::new();
        Self { last }
    }
}

impl<Value: Clone> Keeper<Value> {
    pub fn read(
        &mut self,
        name: &Path,
        now: Instant,
        read: impl FnOnce() -> (Value, Duration),
    ) -> Value {
        let is_fresh =
            |last: &&Reading<Value>| now.saturating_duration_since(last.at) < last.lifetime;
        if let Some(last) = self.last.get(name).filter(is_fresh) {
            return last.value.clone();
        }
        let (value, lifetime) = read();
        let reading = Reading {
            at: now,
            lifetime,
            value: value.clone(),
        };
        self.last.insert(name.into(), reading);
        value
    }
}

#[cfg(test)]
mod tests;
