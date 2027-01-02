use std::io;
use std::path::{Path, PathBuf};

use objc2::rc::autoreleasepool;
use objc2_foundation::{NSFileManager, NSURL};

use super::account::find_home_of_the_account;
use super::{TrashError, show};
use crate::exec::removal::open_same_item;
#[cfg(test)]
use crate::exec::removal::race::{Step, reach};
use crate::model::FileIdentity;
use crate::platform::{Dirs, metadata};

const TRASH: &str = ".Trash";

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
    let place = place.map_err(|reason| TrashError::left_there(path, io::Error::other(reason)))?;
    check_what_arrived(path, identity, place)
}

#[allow(
    clippy::disallowed_methods,
    reason = "moves an item that the gate has cleared, compared right before with what was shown"
)]
fn give_to_macos(address: &NSURL) -> Result<Option<PathBuf>, String> {
    let mut place = None;
    let moved = NSFileManager::defaultManager()
        .trashItemAtURL_resultingItemURL_error(address, Some(&mut place));
    moved.map_err(|error| error.localizedDescription().to_string())?;
    Ok(place.and_then(|place| place.to_file_path()))
}

fn check_what_arrived(
    path: &Path,
    identity: &FileIdentity,
    place: Option<PathBuf>,
) -> Result<PathBuf, TrashError> {
    let unclear = |reason: String| TrashError::Unclear {
        item: path.to_path_buf(),
        reason,
    };
    let Some(place) = place else {
        let reason = "macOS says that it is in the Trash, but not where. Look there";
        return Err(unclear(reason.into()));
    };
    match metadata(&place) {
        Ok(found) if found.identity == *identity => Ok(place),
        Err(error) if error.kind() == io::ErrorKind::PermissionDenied && !path.exists() => {
            Ok(place)
        }
        Ok(_) | Err(_) => Err(unclear(format!(
            "something else took its place at the last moment, and that is now in the Trash at '{}'. Look at both places",
            show(&place)
        ))),
    }
}
