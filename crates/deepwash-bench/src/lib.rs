mod bulk;
mod dates;
mod generate;
#[allow(
    clippy::disallowed_methods,
    reason = "tracked and ignored folders need a real Git index, and this crate never ships"
)]
mod git;
mod layout;
mod platform;
mod projects;
mod random;
mod spec;
mod totals;

pub use generate::generate;
pub use spec::{MIN_FILES, TreeSpec, Truth};

#[cfg(test)]
mod tests;
