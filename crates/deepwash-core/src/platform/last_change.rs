use std::fs::File;
use std::time::SystemTime;

#[cfg(target_os = "macos")]
pub(crate) fn find_date_that_no_program_sets(file: &File) -> Option<SystemTime> {
    use std::os::unix::fs::MetadataExt;
    use std::time::{Duration, UNIX_EPOCH};

    let seconds = file.metadata().ok()?.ctime();
    Some(UNIX_EPOCH + Duration::from_secs(u64::try_from(seconds).ok()?))
}

#[cfg(not(target_os = "macos"))]
pub(crate) fn find_date_that_no_program_sets(_file: &File) -> Option<SystemTime> {
    None
}
