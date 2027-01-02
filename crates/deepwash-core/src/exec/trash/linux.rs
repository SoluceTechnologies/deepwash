mod folders;
mod names;
mod note;
mod place;

use std::ffi::OsStr;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use rustix::fs::{RenameFlags, renameat_with};
use rustix::io::Errno;

use self::folders::TrashFolders;
use self::names::list_names;
use self::note::write_note;
#[cfg(test)]
pub(super) use self::place::choose_trash;
pub(super) use self::place::locate;
use super::TrashError;
use super::error::show;
#[cfg(test)]
use crate::exec::removal::race::{Step, reach};
use crate::exec::removal::{OpenItem, open_same_item};
use crate::model::FileIdentity;
use crate::platform::{metadata, write_local_time};
use crate::safety::Refusal;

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
    };
    check_same_filesystem(trash, path, identity, transfer.folders.volume)?;
    let note = write_note(path, SystemTime::now(), write_local_time);
    for name in list_names(transfer.item.name()) {
        if transfer.take_name(&name, &note)? {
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

struct Transfer<'run> {
    path: &'run Path,
    trash: &'run Path,
    item: OpenItem,
    folders: TrashFolders,
}

impl Transfer<'_> {
    fn take_name(&self, name: &OsStr, note: &[u8]) -> Result<bool, TrashError> {
        #[cfg(test)]
        reach(Step::WritingNote);
        let is_written = self.folders.write_note(name, note);
        if !is_written.map_err(|error| TrashError::left_there(self.path, error))? {
            return Ok(false);
        }
        let moved = self.move_as(name);
        if !matches!(moved, Ok(true) | Err(TrashError::Unclear { .. })) {
            self.folders.remove_note(name);
        }
        moved
    }

    fn move_as(&self, name: &OsStr) -> Result<bool, TrashError> {
        #[cfg(test)]
        reach(Step::ComparingAgain);
        if !self.item.is_still_there() {
            return Err(self.say_replaced());
        }
        #[cfg(test)]
        reach(Step::MovingToTrash);
        let (holder, files) = (self.item.holder(), &self.folders.files);
        match rename(holder, self.item.name(), files, name) {
            Ok(()) if self.item.is_now_in(files, name) => Ok(true),
            Ok(()) => Err(self.give_back(name)),
            Err(Errno::EXIST) => Ok(false),
            Err(Errno::XDEV) => Err(say_other_filesystem(self.trash, self.path)),
            Err(error) => Err(TrashError::left_there(self.path, error)),
        }
    }

    fn give_back(&self, name: &OsStr) -> TrashError {
        #[cfg(test)]
        reach(Step::GivingBack);
        let (holder, files) = (self.item.holder(), &self.folders.files);
        if rename(files, name, holder, self.item.name()).is_ok() {
            return self.say_replaced();
        }
        TrashError::Unclear {
            item: self.path.to_path_buf(),
            reason: format!(
                "something else took its place at the last moment, and that is now in the Trash as '{}'. Look at both places",
                show(Path::new(name))
            ),
        }
    }

    fn say_replaced(&self) -> TrashError {
        Refusal::Replaced {
            path: self.path.to_path_buf(),
        }
        .into()
    }
}

#[allow(
    clippy::disallowed_methods,
    reason = "moves one name between two folders held open, from an item the gate has cleared, and replaces nothing"
)]
fn rename(from: &File, name: &OsStr, to: &File, new_name: &OsStr) -> Result<(), Errno> {
    renameat_with(from, name, to, new_name, RenameFlags::NOREPLACE)
}
