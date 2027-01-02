mod arguments;
mod clean_arguments;
mod conflicts;
mod docker_arguments;
mod installer_arguments;
mod legacy;
mod raw;
mod values;

pub use arguments::{Cli, Command, Global, ItemChoice, PurgeArgs};
pub use clean_arguments::{CleanArgs, RulesAction};
pub use conflicts::find_conflict;
pub use docker_arguments::DockerArgs;
pub use installer_arguments::InstallerArgs;
pub use legacy::legacy_hint;
pub use raw::{explain_misplaced_option, explain_missing_verb, find_command, has_option};

#[cfg(test)]
mod tests;
