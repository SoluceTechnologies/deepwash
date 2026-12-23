use std::time::{Duration, SystemTime, UNIX_EPOCH};

const INTERVALS_PER_SECOND: u64 = 10_000_000;
const NANOSECONDS_PER_INTERVAL: u32 = 100;
const UNIX_EPOCH_IN_INTERVALS: u64 = 116_444_736_000_000_000;

pub fn to_system_time(intervals_since_1601: i64) -> SystemTime {
    let intervals = u64::try_from(intervals_since_1601).unwrap_or(0);
    let distance = to_duration(intervals.abs_diff(UNIX_EPOCH_IN_INTERVALS));
    if intervals >= UNIX_EPOCH_IN_INTERVALS {
        UNIX_EPOCH + distance
    } else {
        UNIX_EPOCH - distance
    }
}

pub fn to_known_time(intervals_since_1601: i64) -> Option<SystemTime> {
    (intervals_since_1601 > 0).then(|| to_system_time(intervals_since_1601))
}

fn to_duration(intervals: u64) -> Duration {
    let remaining_intervals = (intervals % INTERVALS_PER_SECOND) as u32;
    Duration::new(
        intervals / INTERVALS_PER_SECOND,
        remaining_intervals * NANOSECONDS_PER_INTERVAL,
    )
}

#[cfg(test)]
mod tests;
