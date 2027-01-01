mod bulk;
mod caches;
mod dates;
mod explore;
mod generate;
#[allow(
    clippy::disallowed_methods,
    reason = "tracked and ignored folders need a real Git index, and this crate never ships"
)]
mod git;
mod layout;
mod listing;
mod measure;
mod memory;
mod platform;
mod project_scan;
mod projects;
mod random;
mod sampling;
mod spec;
mod speedup;
mod temporary_tree;
mod threads;
mod timing;
mod totals;

pub use explore::explore_folder;
pub use generate::generate;
pub use listing::measure_listing;
pub use measure::measure_folder;
pub use project_scan::measure_project_scan;
pub use sampling::{measure_program, measure_sampling};
pub use spec::{MIN_FILES, TreeSpec, Truth};
pub use speedup::compare_with_one_thread;
pub use temporary_tree::TemporaryTree;

#[cfg(test)]
mod tests;
