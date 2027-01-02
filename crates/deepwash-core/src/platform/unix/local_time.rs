use std::mem::MaybeUninit;
use std::time::{SystemTime, UNIX_EPOCH};

const FIRST_YEAR: i32 = 1900;

pub fn write_local_time(moment: SystemTime) -> Option<String> {
    let seconds = moment.duration_since(UNIX_EPOCH).ok()?.as_secs();
    let seconds = seconds.try_into().ok()?;
    let mut local = MaybeUninit::<libc::tm>::uninit();
    let local = unsafe {
        if libc::localtime_r(&raw const seconds, local.as_mut_ptr()).is_null() {
            return None;
        }
        local.assume_init()
    };
    Some(format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}",
        local.tm_year.checked_add(FIRST_YEAR)?,
        local.tm_mon + 1,
        local.tm_mday,
        local.tm_hour,
        local.tm_min,
        local.tm_sec
    ))
}

#[cfg(test)]
#[allow(
    clippy::disallowed_methods,
    reason = "a test starts itself again with another time zone"
)]
mod tests;
