use std::time::{Duration, SystemTime};

use super::CacheLimit;

const ONE_DAY: Duration = Duration::from_secs(86_400);

#[test]
fn the_age_grows_with_the_time_since_the_preview() {
    let previewed = SystemTime::now();
    let limit = CacheLimit::UnusedSince(previewed - ONE_DAY * 7);
    assert_eq!(limit.count_age(previewed), Some(ONE_DAY * 7));
    assert_eq!(limit.count_age(previewed + ONE_DAY * 2), Some(ONE_DAY * 9));
}

#[test]
fn a_clock_that_went_back_never_means_every_record() {
    let moment = SystemTime::now();
    let limit = CacheLimit::UnusedSince(moment);
    assert_eq!(limit.count_age(moment), None);
    assert_eq!(limit.count_age(moment - ONE_DAY), None);
}

#[test]
fn every_unused_record_is_an_age_of_zero_at_any_time() {
    let age = CacheLimit::EveryUnusedRecord.count_age(SystemTime::now());
    assert_eq!(age, Some(Duration::ZERO));
}
