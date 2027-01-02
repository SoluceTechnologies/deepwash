#[cfg(any(target_os = "macos", test))]
mod apple_stub;
mod arguments;
mod docker;
mod error;
mod find;
mod git;
mod own_programs;
mod program;
mod run;

pub use error::ProbeError;
#[cfg(unix)]
pub(super) use find::is_executable;
#[cfg(unix)]
pub(crate) use find::is_ssh_trusted;
pub(crate) use find::{REPOSITORY_MARK, find_repository};
pub(super) use find::{Surroundings as ProgramSurroundings, find_program};
pub(super) use own_programs::OWN_PROGRAMS;
pub(crate) use own_programs::read_other_programs;
pub(super) use program::start_question;
pub use program::{Program, probe, probe_with_input};

#[cfg(test)]
#[allow(
    clippy::disallowed_methods,
    reason = "tests build repositories and hostile programs in their own temporary folders"
)]
mod tests;
