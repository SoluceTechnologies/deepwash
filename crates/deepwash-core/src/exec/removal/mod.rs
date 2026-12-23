mod descent;
mod error;
#[cfg(test)]
pub(super) mod race;
#[cfg(any(windows, test))]
mod read_only;
mod remove;

#[cfg(unix)]
mod unix;
#[cfg(windows)]
mod windows;

#[cfg(unix)]
use self::unix as system;
#[cfg(windows)]
use self::windows as system;

pub(super) use error::RemovalError;
pub(super) use remove::remove_path;

#[cfg(test)]
#[allow(
    clippy::disallowed_methods,
    reason = "tests move and create entries inside their own temporary folders"
)]
pub(super) mod tests;
