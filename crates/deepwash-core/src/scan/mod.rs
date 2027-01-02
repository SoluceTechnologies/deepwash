mod cache;
mod discover;
mod error;
mod explore;
mod folder;
mod link_count;
mod linked_files;
mod listing;
pub(crate) mod locking;
mod measure;
mod totals;
mod walker;

pub(crate) use cache::locate_totals;
pub use cache::{LastTotals, forget_total, load_totals, remember_total, save_totals};
pub use discover::{Discovery, FolderChooser, FolderContext, NextFolders};
pub use error::WalkerError;
pub use explore::{
    BigFile, EntryKind, Exploration, Explored, FolderEntry, FolderFacts, FolderId, FolderState,
    ListedEntries, OpenedFolder, Tree,
};
pub(crate) use folder::Folder;
pub(crate) use listing::{Listed, describe_mount_point, list_folder};
pub use measure::Measured;
pub(crate) use measure::Sight;
pub use walker::Walker;

#[cfg(test)]
mod tests;
