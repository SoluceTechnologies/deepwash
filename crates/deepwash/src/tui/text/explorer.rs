use deepwash_core::scan::{EntryKind, FolderEntry, FolderState};

use super::{list_some, say_count};
use crate::tui::explorer::{Order, Place};

pub const ABOUT_THE_EXPLORER: &str = "where the space of a folder goes";
pub const READING_THE_FOLDERS: &str = "Reading the folders";
pub const STILL_READING: &str = "still reading, the sizes grow";
pub const READING_AGAIN: &str = "reading again, these sizes are the earlier ones";
pub const A_PART_IS_MISSING: &str = "a part could not be read";
pub const EMPTY_FOLDER: &str = "This folder is empty.";
pub const NO_LARGE_FILE: &str = "No file was found.";
pub const INSIDE_A_MARK: &str = "[+]";
pub const LARGEST_FILES: &str = "largest files";
pub const OLDEST_FILES: &str = "old files";
pub const NO_OLD_FILE: &str = "Every file changed within a year, so there is no old one.";
pub const WAIT_FOR_EVERY_FOLDER: &str =
    "The folders are still being read. Something can be selected when their sizes are known.";
pub const ROW_HAS_CHANGED: &str =
    "The list changed just before that key, so it did not count. Press it again.";
pub const NOT_READ_YET: &str = "This folder has not been read yet. Try again in a moment.";
pub const ONLY_A_FILE: &str =
    "This is not a folder, so there is nothing to open. v shows it in the file manager.";
pub const WAIT_FOR_THE_WALK: &str =
    "The largest files are known when every folder was read. Try again in a moment.";
pub const NOT_LOOKED_AT: &str = "It could not be looked at just now, so it cannot be selected.";
pub const NO_FILE_MANAGER: &str = "The file manager is not opened from here: this terminal is on another computer, runs as the administrator, or has no display. c copies the path.";
pub const SHOWN_IN_THE_FILE_MANAGER: &str = "Shown in the file manager.";
pub const NOT_COPIED: &str = "This path holds characters that a terminal cannot be given safely, so it was not copied. v shows it in the file manager.";

pub fn say_copied(path: &str) -> String {
    format!(
        "Given to the clipboard: {path}   If nothing arrived there, this terminal refuses it: take the path from here."
    )
}

pub fn say_not_listed(problem: &str) -> String {
    format!("This folder could not be listed again, so its files may be missing here: {problem}")
}

pub fn say_gone(folder: &str) -> String {
    format!("'{folder}' is no longer there, so this is the nearest folder above it.")
}

pub fn say_dropped_marks(names: &[String]) -> String {
    format!(
        "No longer selected, because it changed since you selected it: {}.",
        list_some(names)
    )
}

pub fn say_walk_failed(problem: &str) -> String {
    format!("The folders could not be read again, so these sizes are the earlier ones: {problem}")
}

pub fn say_folder_is_marked(folder: &str) -> String {
    format!("'{folder}' is selected, with everything inside it.")
}

pub fn say_inside_a_mark(folder: &str) -> String {
    format!("It is inside '{folder}', which is selected.")
}

pub fn say_which_files(place: Place, count: usize) -> String {
    let files = say_count(count, "file");
    match place {
        Place::Folder => files,
        Place::Largest => format!("The {files} that take the most space, in every folder"),
        Place::Oldest => {
            format!("The {files} that take the most space and did not change for a year")
        }
    }
}

pub fn name_order_of_entries(order: Order) -> &'static str {
    match order {
        Order::Biggest => "Sorted by size, biggest first.",
        Order::Name => "Sorted by name.",
        Order::Oldest => "Sorted by age, oldest first.",
    }
}

pub fn explain_state(entry: &FolderEntry) -> Option<&'static str> {
    match entry.kind {
        EntryKind::Folder(FolderState::MountPoint { is_remote: false }) => Some(
            "Another disk is mounted here, so it is not part of this total. 'deepwash analyze PATH' looks at it.",
        ),
        EntryKind::Folder(FolderState::MountPoint { is_remote: true }) => Some(
            "A network folder is mounted here, so it is not part of this total. It was not asked for anything.",
        ),
        EntryKind::Folder(FolderState::Unreadable) => {
            Some("Your account cannot read this folder, so nobody knows what it holds.")
        }
        EntryKind::Folder(FolderState::PartlyRead) => {
            Some("A part of it could not be read, so it takes at least this much.")
        }
        EntryKind::Folder(FolderState::Walking) => {
            Some("It is still being read, so its size grows.")
        }
        EntryKind::FolderNotWalked => Some(
            "This folder was made, or took the place of another one, after the folders were read. Its size is not known: r reads them again.",
        ),
        EntryKind::Link => Some("This is a link. What it leads to is not counted here."),
        EntryKind::Special => {
            Some("This is not an ordinary file, but a pipe, a socket or a device.")
        }
        EntryKind::Folder(FolderState::Read) | EntryKind::File if entry.holds_shared_files => Some(
            "It has a second name, or holds files that do. Their space counts once, in the first folder that was read.",
        ),
        EntryKind::Folder(FolderState::Read) | EntryKind::File => None,
    }
}
