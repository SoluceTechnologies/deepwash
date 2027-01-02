use std::io;
use std::thread;
use std::time::Duration;

use windows::Win32::Foundation::WIN32_ERROR;

const PAUSE: Duration = Duration::from_millis(10);
const PAUSES: usize = 10;

pub fn retry_while<Outcome>(
    busy: WIN32_ERROR,
    mut attempt: impl FnMut() -> io::Result<Outcome>,
) -> io::Result<Outcome> {
    for _ in 0..PAUSES {
        match attempt() {
            Err(error) if is_error(&error, busy) => thread::sleep(PAUSE),
            outcome => return outcome,
        }
    }
    attempt()
}

pub fn is_error(error: &io::Error, code: WIN32_ERROR) -> bool {
    error.raw_os_error() == Some(code.0.cast_signed())
}

#[cfg(test)]
mod tests;
