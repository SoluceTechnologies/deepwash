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

    pub fn describe(&self, run_count: usize) -> String {
        format!(
            "median of {run_count} runs: {:.3} s\nslowest run: {:.3} s",
            self.median.as_secs_f64(),
            self.slowest.as_secs_f64(),
        )
    }
}

pub fn time<T>(work: impl FnOnce() -> T) -> (T, Duration) {
    let start = Instant::now();
    let outcome = work();
    (outcome, start.elapsed())
}

#[cfg(test)]
mod tests;
