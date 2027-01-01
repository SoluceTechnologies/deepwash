mod cache;
mod discover;
mod error;
mod explore;
mod folder;
mod link_count;
mod linked_files;
pub(crate) mod locking;
mod measure;
mod totals;
mod walker;

pub use cache::{LastTotals, forget_total, load_totals, remember_total, save_totals};
pub use discover::{Discovery, FolderChooser, FolderContext, NextFolders};
pub use error::WalkerError;
pub use explore::{BigFile, Exploration, Explored, FolderFacts, FolderId, FolderState, Tree};
pub use measure::Measured;
pub(crate) use measure::Sight;
pub use walker::Walker;

#[cfg(test)]
mod tests;
