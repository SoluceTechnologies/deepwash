mod addresses;
mod answer;
mod version;

pub(crate) use addresses::NEWEST_VERSIONS;
pub use addresses::{PROJECT, locate_page_of};
pub use answer::{NotUnderstood, choose_newest};
pub use version::Version;

#[cfg(test)]
mod tests;
