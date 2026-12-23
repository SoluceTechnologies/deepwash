#[cfg(any(target_os = "macos", test))]
mod apple_stub;
mod arguments;
mod error;
mod find;
mod git;
mod program;
mod run;

pub use error::ProbeError;
pub(crate) use find::find_repository;
pub use program::{Program, probe, probe_with_input};

#[cfg(test)]
#[allow(
    clippy::disallowed_methods,
    reason = "tests build repositories and hostile programs in their own temporary folders"
)]
mod tests;
