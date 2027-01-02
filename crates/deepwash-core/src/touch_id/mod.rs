mod error;
mod read;
mod words;

pub use error::TouchIdError;
pub use read::{Managed, TouchId, TouchIdState, read_touch_id};

#[cfg(test)]
#[allow(
    clippy::disallowed_methods,
    reason = "tests change the files of a made-up system in their own temporary folder"
)]
mod tests;
