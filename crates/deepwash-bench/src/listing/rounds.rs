use std::time::{Duration, Instant};

use super::samples::Samples;

const WANTED_RUNS: usize = 5;

pub fn run_rounds(
    start: Instant,
    time_limit: Duration,
    round: &mut dyn FnMut(&mut Samples),
) -> (usize, Samples) {
    let mut samples = Samples::default();
    let (mut completed_runs, mut longest_round) = (0, Duration::ZERO);
    while has_time_for_another_round(completed_runs, start.elapsed(), longest_round, time_limit) {
        let round_start = Instant::now();
        round(&mut samples);
        completed_runs += 1;
        longest_round = longest_round.max(round_start.elapsed());
    }
    (completed_runs, samples)
}

pub fn has_time_for_another_round(
    completed_runs: usize,
    elapsed: Duration,
    longest_round: Duration,
    time_limit: Duration,
) -> bool {
    completed_runs == 0 || (completed_runs < WANTED_RUNS && elapsed + longest_round <= time_limit)
}

pub fn describe_runs(completed_runs: usize, time_limit: Duration) -> String {
    if completed_runs == WANTED_RUNS {
        return format!("figures are medians of {completed_runs} runs");
    }
    format!(
        "figures are medians of {completed_runs} runs (with an even number, the slower middle one), \
         fewer than {WANTED_RUNS} to start no round that would end after {} s",
        time_limit.as_secs()
    )
}
