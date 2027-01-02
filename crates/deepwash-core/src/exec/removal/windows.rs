use std::ffi::OsStr;
use std::fs::{File, OpenOptions};
use std::io;
use std::os::windows::fs::OpenOptionsExt;
use std::path::Path;

use windows::Win32::Foundation::ERROR_SHARING_VIOLATION;
use windows::Win32::Storage::FileSystem::{
    DELETE, FILE_ACCESS_RIGHTS, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
    FILE_LIST_DIRECTORY, FILE_READ_ATTRIBUTES, FILE_SHARE_DELETE, FILE_SHARE_MODE, FILE_SHARE_READ,
    FILE_SHARE_WRITE, SYNCHRONIZE,
};

mod deletion;
mod patience;

use self::deletion::remove_open_entry;
use self::patience::retry_while;
use super::descent::Entry;
use crate::platform::{Kind, Meta, describe_open_file, list_open_folder, open_inside};
use crate::safety::{Refusal, explain_read_error};

const LIST_ONLY: FILE_ACCESS_RIGHTS =
    FILE_ACCESS_RIGHTS(FILE_LIST_DIRECTORY.0 | FILE_READ_ATTRIBUTES.0 | SYNCHRONIZE.0);
const LIST_AND_DELETE: FILE_ACCESS_RIGHTS = FILE_ACCESS_RIGHTS(DELETE.0 | LIST_ONLY.0);
const DELETE_ONLY: FILE_ACCESS_RIGHTS = FILE_ACCESS_RIGHTS(DELETE.0 | SYNCHRONIZE.0);
const NOBODY_ELSE: FILE_SHARE_MODE = FILE_SHARE_MODE(0);
const NOBODY_MAY_MOVE_IT: FILE_SHARE_MODE = FILE_SHARE_MODE(FILE_SHARE_READ.0 | FILE_SHARE_WRITE.0);
const SHARED: FILE_SHARE_MODE = FILE_SHARE_MODE(NOBODY_MAY_MOVE_IT.0 | FILE_SHARE_DELETE.0);

pub struct OpenItem {
    item: File,
    meta: Meta,
}

impl OpenItem {
    pub fn open(path: &Path) -> Result<Self, Refusal> {
        retry_while(ERROR_SHARING_VIOLATION, || {
            Self::open_without_following(path, LIST_AND_DELETE, NOBODY_MAY_MOVE_IT)
        })
        .map_err(|source| explain_read_error(path, source))
    }

    pub fn open_when_nobody_uses_it(path: &Path) -> Result<Self, Refusal> {
        retry_while(ERROR_SHARING_VIOLATION, || {
            Self::open_without_following(path, LIST_AND_DELETE, NOBODY_ELSE)
        })
        .map_err(|source| explain_read_error(path, source))
    }

    fn open_without_following(
        path: &Path,
        access: FILE_ACCESS_RIGHTS,
        sharing: FILE_SHARE_MODE,
    ) -> io::Result<Self> {
        let item = OpenOptions::new()
            .access_mode(access.0)
            .share_mode(sharing.0)
            .custom_flags((FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT).0)
            .open(path)?;
        Ok(Self {
            meta: describe_open_file(&item)?,
            item,
        })
    }

    pub fn meta(&self) -> &Meta {
        &self.meta
    }

    pub fn check_may_be_removed(&self) -> io::Result<()> {
        Ok(())
    }

    pub fn check_may_be_emptied(&self) -> io::Result<()> {
        Ok(())
    }

    pub fn open_folders(&self) -> io::Result<OpenFolders> {
        Ok(OpenFolders {
            nested: vec![self.item.try_clone()?],
            volume: self.meta.identity.volume,
        })
    }

    pub fn remove(self) -> io::Result<()> {
        remove_open_entry(&self.item)
    }
}

pub struct OpenFolders {
    nested: Vec<File>,
    volume: u64,
}

impl OpenFolders {
    pub fn list(&self) -> io::Result<Vec<Entry>> {
        let mut entries = Vec::new();
        let mut first_error = None;
        list_open_folder(self.current()?, &mut |entry| match entry {
            Ok(entry) => entries.push(Entry {
                is_folder: matches!(entry.meta.kind, Kind::Dir | Kind::Other),
                name: entry.name,
            }),
            Err(error) => first_error = first_error.take().or(Some(error)),
        })?;
        first_error.map_or(Ok(entries), Err)
    }

    pub fn enter(&mut self, name: &OsStr) -> io::Result<bool> {
        let folder = self.current()?;
        let subfolder = retry_while(ERROR_SHARING_VIOLATION, || {
            open_inside(folder, name, LIST_AND_DELETE, NOBODY_MAY_MOVE_IT)
        })?;
        let meta = describe_open_file(&subfolder)?;
        match meta.kind {
            Kind::File | Kind::Symlink => return Ok(false),
            Kind::Other => {
                return Err(io::Error::new(
                    io::ErrorKind::Unsupported,
                    "another program manages this folder",
                ));
            }
            Kind::Dir if meta.identity.volume != self.volume => {
                return Err(io::Error::new(
                    io::ErrorKind::CrossesDevices,
                    "it is on another filesystem",
                ));
            }
            Kind::Dir => {}
        }
        self.nested.push(subfolder);
        Ok(true)
    }

    pub fn may_hold_beside(&self, name: &OsStr) -> bool {
        let above = self.nested.iter().rev().nth(1);
        let found = above.map(|above| open_inside(above, name, FILE_READ_ATTRIBUTES, SHARED));
        !matches!(found, Some(Err(error)) if error.kind() == io::ErrorKind::NotFound)
    }

    pub fn remove_file(&self, name: &OsStr) -> io::Result<()> {
        let folder = self.current()?;
        let file = retry_while(ERROR_SHARING_VIOLATION, || {
            open_inside(folder, name, DELETE_ONLY, SHARED)
        })?;
        remove_open_entry(&file)
    }

    pub fn leave_and_remove(&mut self, _name: &OsStr) -> io::Result<()> {
        let finished = self.nested.pop().ok_or(io::ErrorKind::NotFound)?;
        remove_open_entry(&finished)
    }

    fn current(&self) -> io::Result<&File> {
        self.nested
            .last()
            .ok_or_else(|| io::ErrorKind::NotFound.into())
    }
}
