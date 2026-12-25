mod completion;
mod config;
mod docker;
mod history;
mod overview;
mod parsing;
mod purge;
mod rights;
mod search;
mod start;

pub use config::ConfigReport;
pub use docker::open_engine_search;
pub use overview::{OverviewReport, ToolReport};
pub use purge::open_project_search;
pub use search::SearchArguments;
pub use start::start;

#[cfg(test)]
#[allow(
    clippy::disallowed_methods,
    reason = "tests start themselves again with a made-up home, and change folders inside it"
)]
mod tests;
