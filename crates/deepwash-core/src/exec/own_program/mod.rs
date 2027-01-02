mod error;
mod install_source;
mod installed;
mod neighbours;
mod plan;
mod records;
mod remove;

pub use error::OwnRemovalError;
pub use install_source::{Advice, InstallSource, OwnProgram};
pub use installed::{InstalledProgram, find_installed_program};
pub use plan::{OwnRemoval, plan_own_removal};
pub use remove::{Step, remove_deepwash};

#[cfg(test)]
#[allow(
    clippy::disallowed_methods,
    reason = "tests replace files and links in their own temporary folder"
)]
mod tests;
