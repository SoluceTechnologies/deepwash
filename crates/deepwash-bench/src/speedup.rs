use std::io;
use std::path::Path;

use deepwash_core::model::CancelToken;
use deepwash_core::scan::{Measured, Walker};

use crate::TemporaryTree;
use crate::measure::start_walker;
use crate::threads::count_available_threads;
use crate::timing::{Timings, time};

const RUNS: usize = 5;
const SEED: u64 = 1;

#[derive(Debug, Clone, Copy)]
pub struct Comparison {
    pub threads: usize,
    pub one_thread: Timings,
    pub all_threads: Timings,
}

impl Comparison {
    fn ratio(&self) -> f64 {
        self.one_thread.median.as_secs_f64() / self.all_threads.median.as_secs_f64()
    }

    pub fn describe(&self) -> String {
        format!(
            "one thread: {:.3} s\n{} threads: {:.3} s\nspeedup: {:.2} (medians of {RUNS} runs)",
            self.one_thread.median.as_secs_f64(),
            self.threads,
            self.all_threads.median.as_secs_f64(),
            self.ratio(),
        )
    }

    pub fn check(&self) -> io::Result<()> {
        match find_required_ratio(self.threads) {
            Some(required) if self.ratio() < required => Err(io::Error::other(format!(
                "the parallel walk must be at least {required:.1} times faster than one thread \
                 with {} threads, and it is {:.2} times faster",
                self.threads,
                self.ratio()
            ))),
            _ => Ok(()),
        }
    }
}

fn find_required_ratio(threads: usize) -> Option<f64> {
    match threads {
        0..=2 => None,
        3 => Some(1.4),
        _ => Some(2.0),
    }
}

pub fn compare_with_one_thread(files: u64) -> io::Result<Comparison> {
    let tree = TemporaryTree::generate(files, SEED)?;
    let comparison = compare_on(tree.root());
    tree.remove()?;
    comparison
}

fn compare_on(root: &Path) -> io::Result<Comparison> {
    let root = root.canonicalize()?;
    let threads = count_available_threads();
    let (one_thread, all_threads) = (start_walker(1)?, start_walker(threads)?);
    let measure = |walker: &Walker| walker.measure(&root, &CancelToken::new());
    let expected = measure(&one_thread);
    let time_checked_walk = |walker: &Walker| {
        let (measured, duration) = time(|| measure(walker));
        refuse_other_entry_count(&expected, &measured)?;
        io::Result::Ok(duration)
    };
    let (mut one_thread_runs, mut all_threads_runs) = (Vec::new(), Vec::new());
    for _ in 0..RUNS {
        one_thread_runs.push(time_checked_walk(&one_thread)?);
        all_threads_runs.push(time_checked_walk(&all_threads)?);
    }
    let summarize = |runs| {
        Timings::from_runs(runs).ok_or_else(|| io::Error::other("at least one run is needed"))
    };
    Ok(Comparison {
        threads,
        one_thread: summarize(one_thread_runs)?,
        all_threads: summarize(all_threads_runs)?,
    })
}

fn refuse_other_entry_count(expected: &Measured, measured: &Measured) -> io::Result<()> {
    if measured.entries == expected.entries {
        return Ok(());
    }
    Err(io::Error::other(format!(
        "two walks of the same tree found {} and {} entries",
        expected.entries, measured.entries
    )))
}

#[cfg(test)]
mod tests;
