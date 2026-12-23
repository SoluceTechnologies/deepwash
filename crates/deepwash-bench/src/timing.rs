use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy)]
pub struct Timings {
    pub median: Duration,
    pub slowest: Duration,
}

impl Timings {
    pub fn from_runs(mut runs: Vec<Duration>) -> Option<Self> {
        runs.sort_unstable();
        Some(Self {
            median: *runs.get(runs.len() / 2)?,
            slowest: *runs.last()?,
        })
    }
}

pub fn time<T>(work: impl FnOnce() -> T) -> (T, Duration) {
    let start = Instant::now();
    let outcome = work();
    (outcome, start.elapsed())
}

#[cfg(test)]
mod tests;
