use std::fs::{File, OpenOptions};
use std::io;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::path::Path;

use windows::Win32::Foundation::HANDLE;
use windows::Win32::Storage::FileSystem::{
    FILE_ACCESS_RIGHTS, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
};

use crate::platform::paths::remove_trailing_separator;

pub fn open_without_following(path: &Path, access: FILE_ACCESS_RIGHTS) -> io::Result<File> {
    OpenOptions::new()
        .access_mode(access.0)
        .custom_flags((FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT).0)
        .open(remove_trailing_separator(path))
}

pub fn borrow_handle(owner: &impl AsRawHandle) -> HANDLE {
    HANDLE(owner.as_raw_handle())
}
