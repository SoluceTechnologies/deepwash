use std::num::NonZeroU64;
use std::time::{Duration, SystemTime};

use super::{CacheAge, CacheLimit};

const ONE_DAY: Duration = Duration::from_secs(86_400);
const SHOWN_AGE: Duration = Duration::from_secs(7 * 86_400);

fn limit_shown_at(previewed: SystemTime) -> CacheLimit {
    CacheLimit::UnusedSince {
        moment: previewed - SHOWN_AGE,
        shown_age: SHOWN_AGE,
    }
}

fn expect_seconds(seconds: u64) -> Option<CacheAge> {
    NonZeroU64::new(seconds).map(CacheAge::SecondsOrMore)
}

#[test]
fn the_age_grows_with_the_time_since_the_preview() {
    let previewed = SystemTime::now();
    let limit = limit_shown_at(previewed);
    assert_eq!(limit.count_age(previewed), expect_seconds(7 * 86_400));
    let later = previewed + ONE_DAY * 2;
    assert_eq!(limit.count_age(later), expect_seconds(9 * 86_400));
}

#[test]
fn an_age_below_the_one_that_was_shown_is_refused() {
    let previewed = SystemTime::now();
    let limit = limit_shown_at(previewed);
    for set_back in [
        Duration::from_micros(1),
        ONE_DAY,
        SHOWN_AGE,
        SHOWN_AGE + ONE_DAY,
    ] {
        assert_eq!(limit.count_age(previewed - set_back), None, "{set_back:?}");
    }
}

#[test]
fn a_part_of_a_second_makes_the_age_longer_and_never_shorter() {
    let previewed = SystemTime::now();
    let limit = limit_shown_at(previewed);
    for part in [Duration::from_micros(1), Duration::from_millis(999)] {
        let age = limit.count_age(previewed + part);
        assert_eq!(age, expect_seconds(7 * 86_400 + 1), "{part:?}");
    }
}

#[test]
fn an_age_of_nothing_never_means_every_record() {
    let moment = SystemTime::now();
    let limit = CacheLimit::UnusedSince {
        moment,
        shown_age: Duration::ZERO,
    };
    assert_eq!(limit.count_age(moment), None);
}

#[test]
fn every_unused_record_has_no_age_at_any_time() {
    let age = CacheLimit::EveryUnusedRecord.count_age(SystemTime::now());
    assert_eq!(age, Some(CacheAge::EveryAge));
}
