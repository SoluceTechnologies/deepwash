pub mod applications;
pub mod config;
pub mod exec;
pub mod journal;
pub mod metrics;
pub mod model;
pub mod platform;
pub mod providers;
pub mod rules;
pub mod run_lock;
pub mod safety;
pub mod sanitize;
pub mod scan;
pub mod touch_id;
pub mod units;
pub mod update;
pub mod upkeep;

mod parallel;
mod selection;
#[cfg(test)]
mod test_dirs;
#[cfg(test)]
#[allow(
    clippy::disallowed_methods,
    reason = "tests build repositories in their own temporary folders"
)]
mod test_git;
#[cfg(target_os = "linux")]
#[cfg(test)]
#[allow(
    clippy::disallowed_methods,
    reason = "tests put a pipe in the place of a file of their own temporary folder"
)]
mod test_pipe;
