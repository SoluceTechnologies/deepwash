mod discover;
mod error;
mod folder;
mod link_count;
mod linked_files;
pub(crate) mod locking;
mod measure;
mod totals;
mod walker;

pub use discover::{Discovery, FolderChooser};
pub use error::WalkerError;
pub use measure::Measured;
pub use walker::Walker;

#[cfg(test)]
mod tests;
