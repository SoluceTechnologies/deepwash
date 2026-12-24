use std::time::{Duration, UNIX_EPOCH};

use super::format_date;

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
