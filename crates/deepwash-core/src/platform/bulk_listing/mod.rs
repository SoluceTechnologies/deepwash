mod attributes;
mod entries;
mod visit;

#[cfg(target_os = "macos")]
pub use attributes::{BulkAttributes, COMMON_ATTRIBUTES, FILE_ATTRIBUTES, LINK, attribute};
#[cfg(target_os = "macos")]
pub use entries::BulkEntry;
#[cfg(target_os = "macos")]
pub use visit::{BulkOutcome, visit_entries};

#[cfg(test)]
mod tests;
