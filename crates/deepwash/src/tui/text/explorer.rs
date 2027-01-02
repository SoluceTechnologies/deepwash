use std::path::Path;

use deepwash_core::providers::analyze::Marked;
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
pub const IN_THE_LIST_OF: &str = "in";
pub const INSIDE_A_MARK: &str = "[+]";
pub const BEING_CHECKED: &str = "[?]";
pub const IS_BEING_CHECKED: &str =
    "Deepwash checks whether it may go to the Trash. It is selected when it may.";
pub const WHAT_A_REPOSITORY_TAKES_ALONG: &str = "Commits that were never pushed, stashes and files that Git ignores, such as .env, go along with a Git repository.";
pub const WAIT_FOR_THE_CHECK: &str =
    "Deepwash still checks whether what you selected may go to the Trash. Try again in a moment.";
pub const LARGEST_FILES: &str = "largest files";
pub const OLDEST_FILES: &str = "old files";
pub const NO_OLD_FILE: &str = "Every file changed within a year, so there is no old one.";
pub const WAIT_FOR_EVERY_FOLDER: &str =
    "The folders are still being read. Something can be selected when their sizes are known.";
pub const ROW_HAS_CHANGED: &str =
    "The list changed just before that key, so it did not count. Press it again.";
pub const NOT_READ_YET: &str = "This folder has not been read yet. Try again in a moment.";
pub const A_LINK: &str = "This is a link. What it leads to is not counted here.";
pub const SHARED_FILES: &str = "It has a second name, or holds files that do. Their space counts once, in the first folder that was read.";
pub const ONLY_A_FILE: &str =
    "This is not a folder, so there is nothing to open. v shows it in the file manager.";
pub const WAIT_FOR_THE_WALK: &str =
    "The largest files are known when every folder was read. Try again in a moment.";
pub const NO_FILE_MANAGER: &str = "The file manager is not opened from here: this terminal is on another computer, runs as the administrator, or has no display. c copies the path.";
pub const SHOWN_IN_THE_FILE_MANAGER: &str = "Shown in the file manager.";
pub const NOT_COPIED: &str = "This path holds characters that a terminal cannot be given safely, so it was not copied. v shows it in the file manager.";

pub const NO_SELECT_ALL_IN_THE_EXPLORER: &str =
    "Nothing was selected: here you choose each file or folder yourself, with Space.";
pub const NO_KEEP_LIST_IN_THE_EXPLORER: &str = "K adds to the keep list from the list of a tool. What you do not select stays here in any case.";
pub const NO_GROUPS_IN_THE_EXPLORER: &str =
    "Files and folders have no groups. s sorts them by size, name or age.";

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

pub fn say_not_selected(name: &str, reason: &str) -> String {
    format!("'{name}' cannot be selected: {reason}")
}

pub fn say_nothing_may_go(reason: &str) -> String {
    format!("Nothing can be selected here: {reason}.")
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

pub fn say_who_offers_it(tool: &str, folder: Option<&str>, number: usize) -> String {
    let what = folder.map_or("It".into(), |folder| {
        format!("It is inside '{folder}', which")
    });
    let verb = if folder.is_some() { "is" } else { "is also" };
    format!("{what} {verb} in the list of {tool}: {number} opens it.")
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

pub fn explain_entry(path: &Path, entry: &FolderEntry, is_walking: bool) -> Option<String> {
    if entry.kind == EntryKind::FolderNotWalked && is_walking {
        return Some(NOT_READ_YET.into());
    }
    let advice = match entry.kind {
        EntryKind::Folder(FolderState::MountPoint { is_remote: false }) => {
            " 'deepwash analyze PATH' looks at it."
        }
        EntryKind::FolderNotWalked => " r reads the folders again.",
        _ => "",
    };
    match Marked::describe(path, entry) {
        Err(objection) => Some(format!("{objection}.{advice}")),
        Ok(_) if entry.kind == EntryKind::Link => Some(A_LINK.into()),
        Ok(marked) if marked.holds_shared_files => Some(SHARED_FILES.into()),
        Ok(_) => None,
    }
}
