mod error;
mod install_source;
mod installed;
mod neighbours;
mod plan;
mod program;
mod records;
mod remove;
mod search;

pub use error::OwnRemovalError;
pub use install_source::InstallSource;
pub use installed::{InstalledProgram, find_installed_program};
pub use plan::{OwnRemoval, plan_own_removal};
pub use program::{Advice, OwnProgram};
pub use remove::{Step, remove_deepwash};

#[cfg(test)]
#[allow(
    clippy::disallowed_methods,
    reason = "tests replace files and links in their own temporary folder"
)]
mod tests;
