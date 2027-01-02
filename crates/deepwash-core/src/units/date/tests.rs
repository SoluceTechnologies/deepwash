use std::time::{Duration, UNIX_EPOCH};

use super::{format_date, format_date_with_seconds};

#[test]
fn dates_follow_the_calendar() {
    let write = |seconds: u64| format_date(UNIX_EPOCH + Duration::from_secs(seconds));
    assert_eq!(write(0), "1970-01-01 00:00 UTC");
    assert_eq!(write(951_782_399), "2000-02-28 23:59 UTC");
    assert_eq!(write(951_782_400), "2000-02-29 00:00 UTC");
    assert_eq!(write(951_868_800), "2000-03-01 00:00 UTC");
    assert_eq!(write(1_735_689_599), "2024-12-31 23:59 UTC");
    assert_eq!(write(4_107_542_400), "2100-03-01 00:00 UTC");
}

#[test]
fn a_date_with_seconds_is_the_same_date() {
    let time = UNIX_EPOCH + Duration::from_secs(1_093_991_528);
    assert_eq!(format_date_with_seconds(time), "2004-08-31 22:32:08 UTC");
    assert_eq!(format_date(time), "2004-08-31 22:32 UTC");
}
