use std::time::{Duration, SystemTime};

const ONE_DAY: Duration = Duration::from_secs(24 * 60 * 60);

pub fn count_days(days: u32) -> Duration {
    ONE_DAY * days
}

pub fn has_reached_age(since: SystemTime, now: SystemTime, days: u32) -> bool {
    now.duration_since(since)
        .is_ok_and(|age| age >= count_days(days))
}
