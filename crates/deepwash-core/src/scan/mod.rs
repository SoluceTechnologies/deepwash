mod cache;
mod discover;
mod error;
mod folder;
mod link_count;
mod linked_files;
pub(crate) mod locking;
mod measure;
mod totals;
mod walker;

pub use cache::{LastTotals, load_totals, save_totals};
pub use discover::{Discovery, FolderChooser, NextFolders};
pub use error::WalkerError;
pub use measure::Measured;
pub(crate) use measure::Sight;
pub use walker::Walker;

#[cfg(test)]
mod tests;
