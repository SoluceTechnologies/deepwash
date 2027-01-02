use std::io;
use std::path::{Path, PathBuf};

use objc2::rc::autoreleasepool;
use objc2_foundation::{NSFileManager, NSURL};

use super::account::find_home_of_the_account;
use super::arrival::Arrival;
use super::{TrashError, show};
use crate::exec::removal::open_same_item;
#[cfg(test)]
use crate::exec::removal::race::{Step, reach};
use crate::model::FileIdentity;
use crate::platform::{Dirs, metadata};

const TRASH: &str = ".Trash";
const PERMISSION_REFUSED: [isize; 2] = [257, 513];

struct Problem {
    text: String,
    is_a_missing_permission: bool,
}

pub(super) fn locate(dirs: &Dirs) -> Result<PathBuf, String> {
    Ok(find_home_of_the_account(dirs)?.join(TRASH))
}

pub(super) fn check(trash: &Path, path: &Path, identity: &FileIdentity) -> Result<(), TrashError> {
    let mut folders = trash.ancestors();
    let volume = folders.find_map(|folder| Some(metadata(folder).ok()?.identity.volume));
    if volume == Some(identity.volume) {
        return Ok(());
    }
    Err(TrashError::OtherFilesystem {
        item: path.to_path_buf(),
        trash: trash.to_path_buf(),
    })
}

pub(super) fn move_there(
    trash: &Path,
    path: &Path,
    identity: &FileIdentity,
) -> Result<PathBuf, TrashError> {
    check(trash, path, identity)?;
    let is_text = path.to_str().is_some();
    let address = is_text.then(|| NSURL::from_file_path(path)).flatten();
    let address = address.ok_or_else(|| {
        TrashError::refuse(
            path,
            "macOS cannot name it exactly. Rename it, then scan again",
        )
    })?;
    drop(open_same_item(path, identity)?);
    #[cfg(test)]
    reach(Step::MovingToTrash);
    let place = autoreleasepool(|_| give_to_macos(&address));
    let place = place.map_err(|reason| explain_failure(path, identity, reason))?;
    check_what_arrived(path, identity, place)
}

#[allow(
    clippy::disallowed_methods,
    reason = "moves an item that the gate has cleared, compared right before with what was shown"
)]
fn give_to_macos(address: &NSURL) -> Result<Option<PathBuf>, Problem> {
    let mut place = None;
    let moved = NSFileManager::defaultManager()
        .trashItemAtURL_resultingItemURL_error(address, Some(&mut place));
    moved.map_err(|error| Problem {
        text: error.localizedDescription().to_string(),
        is_a_missing_permission: PERMISSION_REFUSED.contains(&error.code()),
    })?;
    Ok(place.and_then(|place| place.to_file_path()))
}

fn check_what_arrived(
    path: &Path,
    identity: &FileIdentity,
    place: Option<PathBuf>,
) -> Result<PathBuf, TrashError> {
    let Some(place) = place else {
        let reason = "macOS says that it is in the Trash, but not where. Look there";
        return Err(say_unclear(path, reason.into()));
    };
    let found = metadata(&place).map(|found| found.identity);
    let shown = show(&place);
    let reason = match Arrival::compare(found, *identity) {
        Arrival::Same => return Ok(place),
        Arrival::Other => format!(
            "something else took its place at the last moment, and that is now in the Trash at '{shown}'. Look at both places"
        ),
        Arrival::Missing => format!(
            "it went to the Trash at '{shown}', and another program took it out of the Trash at the same moment, or emptied the Trash"
        ),
        Arrival::Unreadable(error) if is_hidden_by_macos(&error) && is_gone(path) => {
            return Ok(place);
        }
        Arrival::Unreadable(error) => format!(
            "it went to the Trash at '{shown}', and cannot be read there: {error}. Look in the Trash"
        ),
    };
    Err(say_unclear(path, reason))
}

fn explain_failure(path: &Path, identity: &FileIdentity, problem: Problem) -> TrashError {
    let found = metadata(path).map(|found| found.identity);
    match Arrival::compare(found, *identity) {
        Arrival::Same if problem.is_a_missing_permission => TrashError::NeedsPermission {
            item: path.to_path_buf(),
        },
        Arrival::Same => TrashError::left_there(path, io::Error::other(problem.text)),
        Arrival::Other | Arrival::Missing | Arrival::Unreadable(_) => say_unclear(
            path,
            format!(
                "macOS did not move it, and it is no longer where it was: {}",
                problem.text
            ),
        ),
    }
}

fn say_unclear(path: &Path, reason: String) -> TrashError {
    TrashError::Unclear {
        item: path.to_path_buf(),
        reason,
    }
}

fn is_hidden_by_macos(error: &io::Error) -> bool {
    error.kind() == io::ErrorKind::PermissionDenied
}

fn is_gone(path: &Path) -> bool {
    metadata(path).is_err_and(|error| error.kind() == io::ErrorKind::NotFound)
}
