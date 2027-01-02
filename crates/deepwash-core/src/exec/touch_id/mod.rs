mod change;
mod error;
mod policy;
mod read;
mod words;

pub(super) use change::locate_private_copy;
pub use change::{PolicyChange, change_touch_id, plan_touch_id};
pub use error::TouchIdError;
pub use read::{TouchId, read_touch_id};

#[cfg(test)]
#[allow(
    clippy::disallowed_methods,
    reason = "tests replace the files of a made-up system in their own temporary folder"
)]
mod tests;
