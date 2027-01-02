mod analyze;
mod clean;
mod completion;
mod config;
mod docker;
mod elevated;
mod history;
mod installer;
mod nearest;
mod optimize;
mod overview;
mod parsing;
mod purge;
mod remove;
mod rights;
mod rules;
mod search;
mod start;
mod status;
mod touch_id;
mod trashing;
mod uninstall;
mod update;
mod walker;

pub use analyze::{AnalysedEntry, AnalysedFolder, Analysis, start_exploration};
pub use config::ConfigReport;
pub use overview::{OverviewReport, ToolReport};
pub use remove::RemoveReport;
pub use rights::warn_about_a_root_login;
pub use rules::RulesReport;
pub use search::SearchArguments;
pub use start::start;
pub use status::{Sample, Watcher};
pub use trashing::{Allowed, ask_whether_it_may_go, explain_why_nothing_may_go, open_trashing};
pub use update::UpdateReport;

#[cfg(test)]
#[allow(
    clippy::disallowed_methods,
    reason = "tests start themselves again with a made-up home, and change folders inside it"
)]
mod tests;
