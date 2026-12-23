use std::ffi::OsStr;
use std::fs::{File, OpenOptions};
use std::io;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::path::Path;
use std::thread;

use windows::Win32::Foundation::{
    ERROR_DIR_NOT_EMPTY, ERROR_INVALID_FUNCTION, ERROR_INVALID_PARAMETER, ERROR_NOT_SUPPORTED,
    ERROR_SHARING_VIOLATION, HANDLE, WIN32_ERROR,
};
use windows::Win32::Storage::FileSystem::{
    DELETE, FILE_ACCESS_RIGHTS, FILE_DISPOSITION_FLAG_DELETE,
    FILE_DISPOSITION_FLAG_IGNORE_READONLY_ATTRIBUTE, FILE_DISPOSITION_FLAG_POSIX_SEMANTICS,
    FILE_DISPOSITION_INFO, FILE_DISPOSITION_INFO_EX, FILE_DISPOSITION_INFO_EX_FLAGS,
    FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_INFO_BY_HANDLE_CLASS,
    FILE_LIST_DIRECTORY, FILE_READ_ATTRIBUTES, FILE_SHARE_DELETE, FILE_SHARE_MODE, FILE_SHARE_READ,
    FILE_SHARE_WRITE, FileDispositionInfo, FileDispositionInfoEx, SYNCHRONIZE,
    SetFileInformationByHandle,
};

use super::descent::Entry;
use crate::platform::{Kind, Meta, describe_open_file, list_open_folder, open_inside};
use crate::safety::{Refusal, explain_read_error};

const LIST_AND_DELETE: FILE_ACCESS_RIGHTS =
    FILE_ACCESS_RIGHTS(DELETE.0 | FILE_LIST_DIRECTORY.0 | FILE_READ_ATTRIBUTES.0 | SYNCHRONIZE.0);
const DELETE_ONLY: FILE_ACCESS_RIGHTS = FILE_ACCESS_RIGHTS(DELETE.0 | SYNCHRONIZE.0);
const NOBODY_MAY_MOVE_IT: FILE_SHARE_MODE = FILE_SHARE_MODE(FILE_SHARE_READ.0 | FILE_SHARE_WRITE.0);
const SHARED: FILE_SHARE_MODE = FILE_SHARE_MODE(NOBODY_MAY_MOVE_IT.0 | FILE_SHARE_DELETE.0);
const ATTEMPTS_WHILE_BUSY: usize = 50;

pub struct OpenItem {
    item: File,
    meta: Meta,
}

impl OpenItem {
    pub fn open(path: &Path) -> Result<Self, Refusal> {
        Self::open_without_following(path).map_err(|source| explain_read_error(path, source))
    }

    fn open_without_following(path: &Path) -> io::Result<Self> {
        let item = OpenOptions::new()
            .access_mode(LIST_AND_DELETE.0)
            .share_mode(NOBODY_MAY_MOVE_IT.0)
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

    pub fn check_may_be_removed(&self, _keeps_folder: bool) -> io::Result<()> {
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
        let subfolder = open_inside(self.current()?, name, LIST_AND_DELETE, NOBODY_MAY_MOVE_IT)?;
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

fn retry_while<Outcome>(
    busy: WIN32_ERROR,
    mut attempt: impl FnMut() -> io::Result<Outcome>,
) -> io::Result<Outcome> {
    for _ in 1..ATTEMPTS_WHILE_BUSY {
        match attempt() {
            Err(error) if is_error(&error, busy) => thread::yield_now(),
            outcome => return outcome,
        }
    }
    attempt()
}

fn is_error(error: &io::Error, code: WIN32_ERROR) -> bool {
    error.raw_os_error() == Some(code.0.cast_signed())
}

fn remove_open_entry(entry: &File) -> io::Result<()> {
    retry_while(ERROR_DIR_NOT_EMPTY, || mark_for_deletion(entry))
}

fn mark_for_deletion(entry: &File) -> io::Result<()> {
    let at_once_even_if_read_only = FILE_DISPOSITION_INFO_EX {
        Flags: FILE_DISPOSITION_INFO_EX_FLAGS(
            FILE_DISPOSITION_FLAG_DELETE.0
                | FILE_DISPOSITION_FLAG_POSIX_SEMANTICS.0
                | FILE_DISPOSITION_FLAG_IGNORE_READONLY_ATTRIBUTE.0,
        ),
    };
    let not_known_by_the_filesystem = [
        ERROR_INVALID_FUNCTION,
        ERROR_INVALID_PARAMETER,
        ERROR_NOT_SUPPORTED,
    ];
    match set_disposition(entry, FileDispositionInfoEx, &at_once_even_if_read_only) {
        Err(error)
            if not_known_by_the_filesystem
                .iter()
                .any(|code| is_error(&error, *code)) =>
        {
            let when_closed = FILE_DISPOSITION_INFO { DeleteFile: 1 };
            set_disposition(entry, FileDispositionInfo, &when_closed)
        }
        outcome => outcome,
    }
}

#[allow(
    clippy::disallowed_methods,
    reason = "removes an entry held open, reached from an item the gate has cleared"
)]
fn set_disposition<Disposition>(
    entry: &File,
    class: FILE_INFO_BY_HANDLE_CLASS,
    disposition: &Disposition,
) -> io::Result<()> {
    unsafe {
        SetFileInformationByHandle(
            HANDLE(entry.as_raw_handle()),
            class,
            (&raw const *disposition).cast(),
            size_of::<Disposition>() as u32,
        )
    }?;
    Ok(())
}
