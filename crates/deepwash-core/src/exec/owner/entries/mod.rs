mod answer;
mod as_administrator;
mod names;
mod offer;
mod own_program;
mod rows;
mod search;
#[cfg(unix)]
mod unix;
#[cfg(windows)]
mod windows;

#[cfg(unix)]
use self::unix as system;
#[cfg(windows)]
use self::windows as system;

pub use answer::EntryAnswer;
pub use as_administrator::remove_as_the_administrator;
pub(super) use names::{is_fingerprint, is_plain_name};
pub(super) use rows::{SYSTEM_CACHES, WINDOWS_TEMP};
#[cfg(unix)]
pub(super) use unix::is_only_in_the_hands_of;
#[cfg(windows)]
pub(super) use windows::remove_here;

#[cfg(test)]
#[allow(
    clippy::disallowed_methods,
    reason = "tests replace entries of their own temporary folders"
)]
pub mod tests;
