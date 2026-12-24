use std::time::{Duration, SystemTime, UNIX_EPOCH};

use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

pub fn read_date(written: &str) -> Option<SystemTime> {
    let date = OffsetDateTime::parse(written, &Rfc3339).ok()?;
    let seconds = read_seconds(date.unix_timestamp())?;
    seconds.checked_add(Duration::from_nanos(date.nanosecond().into()))
}

pub fn read_seconds(since_1970: i64) -> Option<SystemTime> {
    let seconds = u64::try_from(since_1970).ok()?;
    if seconds == 0 {
        return None;
    }
    UNIX_EPOCH.checked_add(Duration::from_secs(seconds))
}

pub fn read_date_of_the_program(written: &str) -> Option<SystemTime> {
    let mut parts = written.split_whitespace();
    let (day, hour, offset) = (parts.next()?, parts.next()?, parts.next()?);
    let (hours, minutes) = offset.split_at_checked(3)?;
    read_date(&format!("{day}T{hour}{hours}:{minutes}"))
}
