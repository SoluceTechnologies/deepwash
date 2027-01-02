use std::ffi::OsStr;
use std::fs::{File, OpenOptions};
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle};
use std::path::Path;

use windows::Wdk::Foundation::OBJECT_ATTRIBUTES;
use windows::Wdk::Storage::FileSystem::{
    FILE_OPEN_REPARSE_POINT, FILE_SYNCHRONOUS_IO_NONALERT, NtOpenFile,
};
use windows::Win32::Foundation::{
    HANDLE, NTSTATUS, OBJ_DONT_REPARSE, RtlNtStatusToDosError, STATUS_DELETE_PENDING,
    UNICODE_STRING,
};
use windows::Win32::Storage::FileSystem::{
    FILE_ACCESS_RIGHTS, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_MODE,
    ReOpenFile,
};
use windows::Win32::System::IO::IO_STATUS_BLOCK;
use windows::core::PWSTR;

use crate::platform::paths::remove_trailing_separator;

const SEPARATORS: [u16; 2] = [b'\\' as u16, b'/' as u16];

pub fn open_without_following(path: &Path, access: FILE_ACCESS_RIGHTS) -> io::Result<File> {
    OpenOptions::new()
        .access_mode(access.0)
        .custom_flags((FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT).0)
        .open(remove_trailing_separator(path))
}

pub fn open_inside(
    folder: &File,
    name: &OsStr,
    access: FILE_ACCESS_RIGHTS,
    sharing: FILE_SHARE_MODE,
) -> io::Result<File> {
    let mut characters: Vec<u16> = name.encode_wide().collect();
    let name_bytes = u16::try_from(characters.len() * size_of::<u16>());
    let is_one_name = !characters
        .iter()
        .any(|character| SEPARATORS.contains(character));
    let (Ok(name_bytes), true) = (name_bytes, is_one_name) else {
        return Err(io::ErrorKind::InvalidInput.into());
    };
    let name = UNICODE_STRING {
        Length: name_bytes,
        MaximumLength: name_bytes,
        Buffer: PWSTR(characters.as_mut_ptr()),
    };
    let attributes = OBJECT_ATTRIBUTES {
        Length: size_of::<OBJECT_ATTRIBUTES>() as u32,
        RootDirectory: borrow_handle(folder),
        ObjectName: &raw const name,
        Attributes: OBJ_DONT_REPARSE,
        ..Default::default()
    };
    let mut handle = HANDLE::default();
    let mut details = IO_STATUS_BLOCK::default();
    let status = unsafe {
        NtOpenFile(
            &raw mut handle,
            access.0,
            &raw const attributes,
            &raw mut details,
            sharing.0,
            (FILE_OPEN_REPARSE_POINT | FILE_SYNCHRONOUS_IO_NONALERT).0,
        )
    };
    if status.is_err() {
        return Err(translate_status(status));
    }
    Ok(unsafe { File::from_raw_handle(handle.0) })
}

pub fn reopen(
    file: &File,
    access: FILE_ACCESS_RIGHTS,
    sharing: FILE_SHARE_MODE,
) -> io::Result<File> {
    let itself = FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT;
    let handle = unsafe { ReOpenFile(borrow_handle(file), access.0, sharing, itself) }?;
    Ok(unsafe { File::from_raw_handle(handle.0) })
}

pub fn borrow_handle(owner: &impl AsRawHandle) -> HANDLE {
    HANDLE(owner.as_raw_handle())
}

fn translate_status(status: NTSTATUS) -> io::Error {
    if status == STATUS_DELETE_PENDING {
        return io::ErrorKind::NotFound.into();
    }
    let code = unsafe { RtlNtStatusToDosError(status) };
    io::Error::from_raw_os_error(code.cast_signed())
}
