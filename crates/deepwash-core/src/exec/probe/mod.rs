#[cfg(any(target_os = "macos", test))]
mod apple_stub;
mod arguments;
mod docker;
mod error;
mod find;
mod git;
mod installed;
mod own_programs;
mod program;
mod run;

pub use error::ProbeError;
pub(super) use find::is_executable;
#[cfg(unix)]
pub(crate) use find::is_ssh_trusted;
pub(crate) use find::{REPOSITORY_MARK, find_repository};
pub(crate) use installed::{
    CASKS, DEBIAN_OWNERS, DEBIAN_PACKAGES, DEBIAN_PACKAGES_CHOSEN_BY_HAND, FLATPAKS, LAST_USE,
    PACMAN_OWNERS, PACMAN_PACKAGES, Question, RPM_OWNERS, RPM_PACKAGES, SNAPS,
};
pub(crate) use own_programs::read_other_programs;
pub(crate) use program::ask;
pub use program::{Program, probe, probe_with_input};

#[cfg(test)]
#[allow(
    clippy::disallowed_methods,
    reason = "tests build repositories and hostile programs in their own temporary folders"
)]
mod tests;
