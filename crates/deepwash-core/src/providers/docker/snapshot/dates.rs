use std::time::{Duration, SystemTime, UNIX_EPOCH};

use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

pub struct UnreadableDate;

type WrittenDate = Result<Option<SystemTime>, UnreadableDate>;

pub fn read_date(written: &str) -> WrittenDate {
    if written.is_empty() {
        return Ok(None);
    }
    let date = OffsetDateTime::parse(written, &Rfc3339).map_err(|_| UnreadableDate)?;
    let nanoseconds = Duration::from_nanos(date.nanosecond().into());
    let seconds = read_seconds(date.unix_timestamp());
    Ok(seconds.and_then(|seconds| seconds.checked_add(nanoseconds)))
}

pub fn read_seconds(since_1970: i64) -> Option<SystemTime> {
    let seconds = u64::try_from(since_1970).ok()?;
    if seconds == 0 {
        return None;
    }
    UNIX_EPOCH.checked_add(Duration::from_secs(seconds))
}

pub fn read_date_of_the_program(written: &str) -> WrittenDate {
    if written.is_empty() {
        return Ok(None);
    }
    read_date(&write_as_the_engine_does(written).ok_or(UnreadableDate)?)
}

fn write_as_the_engine_does(written: &str) -> Option<String> {
    let mut parts = written.split_whitespace();
    let (day, hour, offset) = (parts.next()?, parts.next()?, parts.next()?);
    let (hours, minutes) = offset.split_at_checked(3)?;
    Some(format!("{day}T{hour}{hours}:{minutes}"))
}
