mod folders;
mod names;
mod note;
mod place;
mod transfer;

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use self::folders::TrashFolders;
use self::names::list_names;
use self::note::write_note;
#[cfg(test)]
pub(super) use self::place::choose_trash;
pub(super) use self::place::locate;
use self::transfer::Transfer;
#[cfg(test)]
pub(super) use self::transfer::explain_note;
use super::TrashError;
use crate::exec::removal::open_same_item;
use crate::model::FileIdentity;
use crate::platform::{metadata, write_local_time};

pub(super) fn check(trash: &Path, path: &Path, identity: &FileIdentity) -> Result<(), TrashError> {
    let volume = match TrashFolders::find(trash, path)? {
        Some(folders) => folders.volume,
        None => read_volume_around(trash)
            .ok_or_else(|| TrashError::refuse(path, "the place of the Trash cannot be read"))?,
    };
    check_same_filesystem(trash, path, identity, volume)
}

pub(super) fn move_there(
    trash: &Path,
    path: &Path,
    identity: &FileIdentity,
) -> Result<PathBuf, TrashError> {
    let item = open_same_item(path, identity)?;
    check(trash, path, identity)?;
    let transfer = Transfer {
        path,
        trash,
        item,
        folders: TrashFolders::make(trash, path)?,
        text: write_note(path, SystemTime::now(), write_local_time),
    };
    check_same_filesystem(trash, path, identity, transfer.folders.volume)?;
    for name in list_names(transfer.item.name()) {
        if transfer.take_name(&name)? {
            return Ok(trash.join(folders::FILES).join(name));
        }
    }
    let reason = "too many things of the same name are in the Trash. Empty it first";
    Err(TrashError::refuse(path, reason))
}

fn check_same_filesystem(
    trash: &Path,
    path: &Path,
    identity: &FileIdentity,
    volume: u64,
) -> Result<(), TrashError> {
    if identity.volume == volume {
        Ok(())
    } else {
        Err(say_other_filesystem(trash, path))
    }
}

fn say_other_filesystem(trash: &Path, path: &Path) -> TrashError {
    TrashError::OtherFilesystem {
        item: path.to_path_buf(),
        trash: trash.to_path_buf(),
    }
}

fn read_volume_around(trash: &Path) -> Option<u64> {
    let mut folders = trash.ancestors();
    folders.find_map(|folder| Some(metadata(folder).ok()?.identity.volume))
}
