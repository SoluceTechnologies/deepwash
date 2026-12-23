use std::time::{Duration, UNIX_EPOCH};

use super::{to_known_time, to_system_time};

const UNIX_EPOCH_IN_INTERVALS: i64 = 116_444_736_000_000_000;

#[test]
fn intervals_become_the_same_moment() {
    assert_eq!(to_system_time(UNIX_EPOCH_IN_INTERVALS), UNIX_EPOCH);
    assert_eq!(
        to_system_time(UNIX_EPOCH_IN_INTERVALS + 15_000_001),
        UNIX_EPOCH + Duration::new(1, 500_000_100)
    );
    assert_eq!(
        to_system_time(UNIX_EPOCH_IN_INTERVALS - 10_000_000),
        UNIX_EPOCH - Duration::from_secs(1)
    );
}

#[test]
fn extreme_values_do_not_panic() {
    for intervals in [i64::MIN, -1, 0, i64::MAX] {
        to_system_time(intervals);
    }
}

#[test]
fn time_that_is_not_recorded_is_unknown() {
    assert_eq!(to_known_time(0), None);
    assert_eq!(to_known_time(UNIX_EPOCH_IN_INTERVALS), Some(UNIX_EPOCH));
}
