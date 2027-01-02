use super::{Comparison, Verdict, find_required_ratio, judge};
use crate::timing::Timings;
use std::time::Duration;

fn compare(threads: usize, one_thread_seconds: u64, all_threads_seconds: u64) -> Comparison {
    let timings = |seconds| Timings::from_runs(vec![Duration::from_secs(seconds)]).unwrap();
    Comparison {
        threads,
        one_thread: timings(one_thread_seconds),
        all_threads: timings(all_threads_seconds),
    }
}

#[test]
fn required_ratio_depends_on_the_number_of_threads() {
    let expected = [
        (1, None),
        (2, None),
        (3, Some(1.4)),
        (4, Some(2.0)),
        (64, Some(2.0)),
    ];
    for (threads, ratio) in expected {
        assert_eq!(find_required_ratio(threads), ratio, "{threads} threads");
    }
}

#[test]
fn walk_below_the_required_ratio_is_refused() {
    assert!(compare(4, 20, 10).check().is_ok());
    assert!(compare(4, 19, 10).check().is_err());
    assert!(compare(3, 14, 10).check().is_ok());
    assert!(compare(3, 13, 10).check().is_err());
    assert!(compare(2, 10, 10).check().is_ok());
}

#[test]
fn a_round_that_meets_the_ratio_passes_at_once() {
    assert_eq!(judge(&[compare(4, 20, 10)]), Verdict::Passed);
    assert_eq!(
        judge(&[compare(4, 16, 10), compare(4, 16, 10), compare(4, 21, 10)]),
        Verdict::Passed
    );
}

#[test]
fn a_slow_round_is_measured_again_twice_at_most() {
    let slow = compare(4, 16, 10);
    assert_eq!(judge(&[slow]), Verdict::MeasureAgain);
    assert_eq!(judge(&[slow, slow]), Verdict::MeasureAgain);
    assert_eq!(judge(&[slow, slow, slow]), Verdict::TooSlow);
}

#[test]
fn a_walk_that_lost_its_parallelism_fails_after_three_rounds() {
    let serial = compare(3, 10, 10);
    assert_eq!(judge(&[serial, serial, serial]), Verdict::TooSlow);
}

#[test]
fn two_threads_or_fewer_are_never_measured_again() {
    assert_eq!(judge(&[compare(2, 10, 10)]), Verdict::Passed);
}
