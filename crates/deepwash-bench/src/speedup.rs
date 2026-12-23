use std::io;
use std::path::Path;

use deepwash_core::model::CancelToken;
use deepwash_core::scan::{Measured, Walker};

use crate::TemporaryTree;
use crate::measure::start_walker;
use crate::threads::count_available_threads;
use crate::timing::{Timings, time};

const RUNS: usize = 5;
const MOST_ROUNDS: usize = 3;
const SEED: u64 = 1;

#[derive(Debug, PartialEq, Eq)]
enum Verdict {
    Passed,
    MeasureAgain,
    TooSlow,
}

#[derive(Debug, Clone, Copy)]
struct Comparison {
    threads: usize,
    one_thread: Timings,
    all_threads: Timings,
}

impl Comparison {
    fn ratio(&self) -> f64 {
        self.one_thread.median.as_secs_f64() / self.all_threads.median.as_secs_f64()
    }

    fn describe(&self) -> String {
        format!(
            "one thread: {:.3} s\n{} threads: {:.3} s\nspeedup: {:.2} (medians of {RUNS} runs)",
            self.one_thread.median.as_secs_f64(),
            self.threads,
            self.all_threads.median.as_secs_f64(),
            self.ratio(),
        )
    }

    fn check(&self) -> io::Result<()> {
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

fn judge(rounds: &[Comparison]) -> Verdict {
    match rounds.last() {
        Some(last) if last.check().is_ok() => Verdict::Passed,
        Some(_) if rounds.len() < MOST_ROUNDS => Verdict::MeasureAgain,
        _ => Verdict::TooSlow,
    }
}

pub fn compare_with_one_thread(files: u64, report: &mut dyn FnMut(&str)) -> io::Result<()> {
    let tree = TemporaryTree::generate(files, SEED)?;
    let outcome = measure_until_judged(tree.root(), report);
    tree.remove()?;
    outcome
}

fn measure_until_judged(root: &Path, report: &mut dyn FnMut(&str)) -> io::Result<()> {
    let mut rounds = Vec::new();
    loop {
        let comparison = compare_on(root)?;
        rounds.push(comparison);
        report(&format!(
            "round {} of at most {MOST_ROUNDS}\n{}",
            rounds.len(),
            comparison.describe()
        ));
        match judge(&rounds) {
            Verdict::Passed => return Ok(()),
            Verdict::MeasureAgain => {}
            Verdict::TooSlow => return comparison.check(),
        }
    }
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
