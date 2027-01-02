use std::time::Duration;

use super::rounds::{describe_runs, has_time_for_another_round};
use super::samples::Samples;

const SECOND: Duration = Duration::from_secs(1);
const LIMIT: Duration = Duration::from_secs(150);

#[test]
fn the_first_round_always_runs() {
    assert!(has_time_for_another_round(
        0,
        900 * SECOND,
        900 * SECOND,
        LIMIT
    ));
}

#[test]
fn rounds_stop_at_five() {
    assert!(has_time_for_another_round(4, SECOND, SECOND, LIMIT));
    assert!(!has_time_for_another_round(5, SECOND, SECOND, LIMIT));
}

#[test]
fn a_round_that_would_pass_the_time_limit_does_not_start() {
    assert!(has_time_for_another_round(
        1,
        100 * SECOND,
        50 * SECOND,
        LIMIT
    ));
    assert!(!has_time_for_another_round(
        1,
        101 * SECOND,
        50 * SECOND,
        LIMIT
    ));
}

#[test]
fn the_runs_behind_the_medians_are_said() {
    assert_eq!(describe_runs(5, LIMIT), "figures are medians of 5 runs");
    assert_eq!(
        describe_runs(2, LIMIT),
        "figures are medians of 2 runs (with an even number, the slower middle one), \
         fewer than 5 to start no round that would end after 150 s"
    );
}

#[test]
fn a_failed_measurement_is_named_and_keeps_the_other_figures() {
    let mut samples = Samples::default();
    samples.add("openat".to_string(), SECOND);
    samples.fail("bulk pass".to_string(), "getattrlistbulk: refused");
    assert!(samples.has_failed("bulk pass"));
    assert!(!samples.has_failed("openat"));
    assert!(samples.has_failures());
    assert_eq!(
        samples.describe(),
        "openat: 1000.0 ms\nbulk pass: failed: getattrlistbulk: refused\n"
    );
}
