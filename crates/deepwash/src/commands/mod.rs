mod completion;
mod config;
mod docker;
mod history;
mod parsing;
mod purge;
mod rights;
mod start;

pub use config::ConfigReport;
pub use docker::open_engine_search;
pub use purge::open_project_search;
pub use start::start;

#[cfg(test)]
#[allow(
    clippy::disallowed_methods,
    reason = "tests start themselves again with a made-up home, and change folders inside it"
)]
mod tests;
