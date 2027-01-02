mod analyze_arguments;
mod arguments;
mod clean_arguments;
mod conflicts;
mod docker_arguments;
mod legacy;
mod raw;
mod remove_arguments;
mod status_arguments;
mod touch_id_arguments;
mod values;

pub use analyze_arguments::AnalyzeArgs;
pub use arguments::{Cli, Command, Global, ItemChoice, PurgeArgs};
pub use clean_arguments::{CleanArgs, RulesAction};
pub use conflicts::find_conflict;
pub use docker_arguments::DockerArgs;
pub use legacy::legacy_hint;
pub use raw::{explain_misplaced_option, explain_missing_verb, find_command, has_option};
pub use remove_arguments::RemoveArgs;
pub use status_arguments::StatusArgs;
pub use touch_id_arguments::TouchIdAction;

#[cfg(test)]
mod tests;
