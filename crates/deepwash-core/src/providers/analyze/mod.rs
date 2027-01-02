mod choice;
mod guard;

pub use choice::{Marked, plan_removal};
pub use guard::AnalyzeGuard;

#[cfg(test)]
#[allow(
    clippy::disallowed_methods,
    reason = "tests change files, repositories and programs in their own temporary folders"
)]
pub(crate) mod tests;
