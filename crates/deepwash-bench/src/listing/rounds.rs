use std::time::Duration;

const WANTED_RUNS: usize = 5;
const TIME_LIMIT: Duration = Duration::from_secs(150);

pub fn has_time_for_another_round(
    completed_runs: usize,
    elapsed: Duration,
    longest_round: Duration,
) -> bool {
    completed_runs == 0 || (completed_runs < WANTED_RUNS && elapsed + longest_round <= TIME_LIMIT)
}

pub fn describe_runs(completed_runs: usize) -> String {
    if completed_runs == WANTED_RUNS {
        return format!("runs: {completed_runs}");
    }
    format!(
        "runs: {completed_runs} of {WANTED_RUNS}, to start no round that would end after {} s",
        TIME_LIMIT.as_secs()
    )
}
