use std::time::{Duration, SystemTime, UNIX_EPOCH};

use super::LastRun::{self, Ended, NeverStarted};

fn at(seconds: u64) -> Option<SystemTime> {
    Some(UNIX_EPOCH + Duration::from_secs(seconds))
}

fn end(started: Option<SystemTime>, finished: Option<SystemTime>) -> LastRun {
    Ended { started, finished }
}

#[test]
fn a_run_is_the_same_only_with_every_date_equal() {
    let shown = end(at(1), at(5));
    assert!(shown.is_surely_the_same(shown));
    assert!(end(None, at(5)).is_surely_the_same(end(None, at(5))));
    assert!(NeverStarted.is_surely_the_same(NeverStarted));
    for other in [
        end(at(1), at(6)),
        end(at(2), at(5)),
        end(None, at(5)),
        end(at(1), None),
        NeverStarted,
    ] {
        assert!(!shown.is_surely_the_same(other), "{other:?}");
        assert!(!other.is_surely_the_same(shown), "{other:?}");
    }
}

#[test]
fn two_missing_exit_dates_prove_nothing() {
    for undated in [end(None, None), end(at(1), None)] {
        assert!(!undated.is_surely_the_same(undated), "{undated:?}");
    }
}
