mod analyze;
mod clean;
mod completion;
mod config;
mod docker;
mod history;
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
mod update;
mod walker;

pub use analyze::{AnalysedEntry, AnalysedFolder, Analysis, start_exploration};
pub use config::ConfigReport;
pub use overview::{OverviewReport, ToolReport};
pub use remove::RemoveReport;
pub use rules::RulesReport;
pub use search::SearchArguments;
pub use start::start;
pub use status::{Sample, Watcher};
pub use update::UpdateReport;

#[cfg(test)]
#[allow(
    clippy::disallowed_methods,
    reason = "tests start themselves again with a made-up home, and change folders inside it"
)]
mod tests;
