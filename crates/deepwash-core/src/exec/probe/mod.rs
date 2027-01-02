#[cfg(any(target_os = "macos", test))]
mod apple_stub;
mod arguments;
mod docker;
mod error;
mod find;
mod git;
mod installed;
mod newest_version;
mod own_programs;
mod program;
mod rpm_packages;
mod run;
mod upkeep;

pub use error::ProbeError;
pub(crate) use find::REPOSITORY_MARK;
pub(super) use find::is_executable;
#[cfg(unix)]
pub(crate) use find::is_ssh_trusted;
pub(super) use find::{Surroundings as ProgramSurroundings, find_program};
pub(crate) use installed::{
    DEBIAN_FILES, DEBIAN_OWNERS, DEBIAN_PACKAGES, DEBIAN_PACKAGES_CHOSEN_BY_HAND, LAST_USE,
    PACMAN_FILES, PACMAN_OWNER_OF_ONE_FILE, PACMAN_OWNERS, PACMAN_PACKAGES, Question, RPM_FILES,
    RPM_OWNERS, RPM_PACKAGES, SNAPS,
};
pub use newest_version::{NoAnswer, ask_for_the_newest_version};
pub(super) use own_programs::OWN_PROGRAMS;
pub(crate) use own_programs::read_other_programs;
#[cfg(all(test, target_os = "linux"))]
pub(super) use program::find_for_root;
pub(super) use program::start_question;
pub use program::{Program, probe, probe_with_input};
pub(crate) use program::{ask, ask_in};
pub(crate) use rpm_packages::has_packages_of_rpm;
pub(crate) use upkeep::{
    DAMAGED_PROPERTY_LISTS, FAILED_SERVICES, FAILED_SERVICES_OF_THE_USER, LAST_OPTIMIZATIONS,
    TRIM_TIMER, UNNEEDED_DEBIAN_PACKAGES, UNNEEDED_DEBIAN_PACKAGES_FOR_AN_ADMINISTRATOR,
    UNNEEDED_PACMAN_PACKAGES,
};

#[cfg(test)]
#[allow(
    clippy::disallowed_methods,
    reason = "tests build repositories and hostile programs in their own temporary folders"
)]
mod tests;
