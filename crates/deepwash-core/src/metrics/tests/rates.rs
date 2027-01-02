use std::collections::HashMap;
use std::time::{Duration, Instant, SystemTime};

use crate::metrics::rates::{Counters, Moment, NoRate, Pace};

const SECOND: Duration = Duration::from_secs(1);

fn start_at() -> Moment {
    Moment {
        steady: Instant::now(),
        clock: SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000),
    }
}

fn wait(moment: Moment, steady: Duration, clock: Duration) -> Moment {
    Moment {
        steady: moment.steady + steady,
        clock: moment.clock + clock,
    }
}

fn count(value: u64) -> HashMap<&'static str, u64> {
    HashMap::from([("disk", value)])
}

#[test]
fn rates_need_two_samples() {
    let mut pace = Pace::new(SECOND);
    let first = start_at();
    assert_eq!(pace.advance(first), Err(NoRate::FirstSample));
    assert_eq!(pace.advance(wait(first, SECOND, SECOND)), Ok(SECOND));

    let mut counters = Counters::default();
    assert!(counters.advance(count(500), None).is_empty());
    let rates = counters.advance(count(1_500), Some(Duration::from_secs(2)));
    assert_eq!(rates["disk"], Some(500.0));
}

#[test]
fn a_counter_that_went_back_gives_no_rate() {
    let mut counters = Counters::default();
    counters.advance(count(1_500), None);
    assert_eq!(counters.advance(count(20), Some(SECOND))["disk"], None);
    assert_eq!(
        counters.advance(count(50), Some(SECOND))["disk"],
        Some(30.0)
    );
}

#[test]
fn a_counter_that_did_not_move_gives_a_rate_of_zero() {
    let mut counters = Counters::default();
    counters.advance(count(40), None);
    assert_eq!(counters.advance(count(40), Some(SECOND))["disk"], Some(0.0));
}

#[test]
fn a_counter_that_was_missing_once_starts_again() {
    let mut counters = Counters::default();
    counters.advance(count(40), None);
    counters.advance(HashMap::new(), Some(SECOND));
    assert!(counters.advance(count(90), Some(SECOND)).is_empty());
}

#[test]
fn a_gap_longer_than_ten_intervals_gives_no_rate() {
    for (gap, is_known) in [(10, true), (11, false)] {
        let mut pace = Pace::new(SECOND);
        let first = start_at();
        let _ = pace.advance(first);
        let gap = SECOND * gap;
        let expected = if is_known {
            Ok(gap)
        } else {
            Err(NoRate::LongGap)
        };
        assert_eq!(pace.advance(wait(first, gap, gap)), expected);
        let next = wait(first, gap + SECOND, gap + SECOND);
        assert_eq!(pace.advance(next), Ok(SECOND));
    }
    let mut slow_pace = Pace::new(SECOND * 60);
    let first = start_at();
    let _ = slow_pace.advance(first);
    let later = wait(first, SECOND * 60, SECOND * 60);
    assert_eq!(slow_pace.advance(later), Ok(SECOND * 60));
}

#[test]
fn a_sleep_that_only_the_clock_has_seen_gives_no_rate() {
    let mut pace = Pace::new(SECOND);
    let first = start_at();
    let _ = pace.advance(first);
    let after_sleep = wait(first, SECOND, SECOND * 3_600);
    assert_eq!(pace.advance(after_sleep), Err(NoRate::LongGap));
}

#[test]
fn a_clock_set_back_does_not_stop_the_rates() {
    let mut pace = Pace::new(SECOND);
    let first = start_at();
    let _ = pace.advance(first);
    let mut second = wait(first, SECOND, Duration::ZERO);
    second.clock -= SECOND * 3_600;
    assert_eq!(pace.advance(second), Ok(SECOND));
}

#[test]
fn two_samples_at_nearly_the_same_moment_give_no_rate() {
    let mut pace = Pace::new(SECOND);
    let first = start_at();
    let _ = pace.advance(first);
    let soon = Duration::from_millis(20);
    assert_eq!(pace.advance(wait(first, soon, soon)), Err(NoRate::ShortGap));
}
