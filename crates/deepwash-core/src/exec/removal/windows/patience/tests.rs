use std::io;

use windows::Win32::Foundation::{ERROR_ACCESS_DENIED, ERROR_SHARING_VIOLATION, WIN32_ERROR};

use super::retry_while;

fn count_attempts(mut errors: Vec<WIN32_ERROR>) -> (usize, bool) {
    let mut attempts = 0;
    let outcome = retry_while(ERROR_SHARING_VIOLATION, || {
        attempts += 1;
        errors.pop().map_or(Ok(()), |error| {
            Err(io::Error::from_raw_os_error(error.0.cast_signed()))
        })
    });
    (attempts, outcome.is_ok())
}

#[test]
fn a_busy_entry_is_tried_again_for_a_short_time_only() {
    assert_eq!(count_attempts(vec![ERROR_SHARING_VIOLATION; 3]), (4, true));
    assert_eq!(
        count_attempts(vec![ERROR_SHARING_VIOLATION; 100]),
        (11, false)
    );
}

#[test]
fn another_error_is_reported_at_once() {
    assert_eq!(count_attempts(vec![ERROR_ACCESS_DENIED; 3]), (1, false));
}
