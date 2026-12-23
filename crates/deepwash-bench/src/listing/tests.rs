use std::time::Duration;

use super::rounds::{describe_runs, has_time_for_another_round};

const SECOND: Duration = Duration::from_secs(1);

#[test]
fn the_first_round_always_runs() {
    assert!(has_time_for_another_round(0, 900 * SECOND, 900 * SECOND));
}

#[test]
fn rounds_stop_at_five() {
    assert!(has_time_for_another_round(4, SECOND, SECOND));
    assert!(!has_time_for_another_round(5, SECOND, SECOND));
}

#[test]
fn a_round_that_would_pass_the_time_limit_does_not_start() {
    assert!(has_time_for_another_round(1, 100 * SECOND, 50 * SECOND));
    assert!(!has_time_for_another_round(1, 101 * SECOND, 50 * SECOND));
}

#[test]
fn fewer_runs_than_wanted_are_said_so() {
    assert_eq!(describe_runs(5), "runs: 5");
    assert_eq!(
        describe_runs(2),
        "runs: 2 of 5, to start no round that would end after 150 s"
    );
}
