use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub fn to_system_time(seconds: i64, nanoseconds: i64) -> Option<SystemTime> {
    let whole_seconds = Duration::from_secs(seconds.unsigned_abs());
    let start = if seconds < 0 {
        UNIX_EPOCH.checked_sub(whole_seconds)
    } else {
        UNIX_EPOCH.checked_add(whole_seconds)
    };
    start?.checked_add(Duration::from_nanos(u64::try_from(nanoseconds).ok()?))
}
