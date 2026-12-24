use std::time::{Duration, SystemTime, UNIX_EPOCH};

use deepwash_core::model::Size;

use super::{say_age, say_count, say_date, say_size};

#[test]
fn a_size_that_is_not_exact_says_so() {
    assert_eq!(say_size(Size::Exact(1_200_000)), "1.2 MB");
    assert_eq!(say_size(Size::AtLeast(1_200_000)), "at least 1.2 MB");
    assert_eq!(say_size(Size::Estimated(1_200_000)), "estimated 1.2 MB");
    assert_eq!(say_size(Size::Unknown), "unknown size");
}

#[test]
fn ages_are_whole_days_and_a_date_to_come_gives_none() {
    let now = SystemTime::now();
    let hours = |count: u64| Some(now - Duration::from_secs(count * 60 * 60));
    assert_eq!(say_age(hours(23), now), "today");
    assert_eq!(say_age(hours(47), now), "1 day");
    assert_eq!(say_age(hours(48), now), "2 days");
    assert_eq!(say_age(None, now), "unknown age");
    let tomorrow = now + Duration::from_secs(60 * 60 * 24);
    assert_eq!(say_age(Some(tomorrow), now), "unknown age");
}

#[test]
fn dates_follow_the_calendar() {
    let say = |seconds: u64| say_date(UNIX_EPOCH + Duration::from_secs(seconds));
    assert_eq!(say(0), "1970-01-01 00:00 UTC");
    assert_eq!(say(951_782_399), "2000-02-28 23:59 UTC");
    assert_eq!(say(951_782_400), "2000-02-29 00:00 UTC");
    assert_eq!(say(951_868_800), "2000-03-01 00:00 UTC");
    assert_eq!(say(1_735_689_599), "2024-12-31 23:59 UTC");
    assert_eq!(say(4_107_542_400), "2100-03-01 00:00 UTC");
}

#[test]
fn only_one_is_singular() {
    let counts = [0, 1, 2].map(|count| say_count(count, "item"));
    assert_eq!(counts, ["0 items", "1 item", "2 items"]);
}
