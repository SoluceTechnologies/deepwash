mod clean;
mod completion;
mod config;
mod docker;
mod elevated;
mod history;
mod installer;
mod nearest;
mod overview;
mod parsing;
mod purge;
mod rights;
mod rules;
mod search;
mod start;
mod walker;

pub use config::ConfigReport;
pub use overview::{OverviewReport, ToolReport};
pub use rules::RulesReport;
pub use search::SearchArguments;
pub use start::start;

#[cfg(test)]
#[allow(
    clippy::disallowed_methods,
    reason = "tests start themselves again with a made-up home, and change folders inside it"
)]
mod tests;
