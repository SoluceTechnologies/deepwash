use std::fs::File;
use std::io;
use std::os::windows::fs::MetadataExt;
use std::os::windows::io::AsRawHandle;

use windows::Win32::Foundation::{
    ERROR_ACCESS_DENIED, ERROR_DIR_NOT_EMPTY, ERROR_INVALID_FUNCTION, ERROR_INVALID_PARAMETER,
    ERROR_NOT_SUPPORTED, HANDLE,
};
use windows::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_NORMAL, FILE_ATTRIBUTE_READONLY, FILE_BASIC_INFO, FILE_DISPOSITION_FLAG_DELETE,
    FILE_DISPOSITION_FLAG_IGNORE_READONLY_ATTRIBUTE, FILE_DISPOSITION_FLAG_POSIX_SEMANTICS,
    FILE_DISPOSITION_INFO, FILE_DISPOSITION_INFO_EX, FILE_DISPOSITION_INFO_EX_FLAGS,
    FILE_INFO_BY_HANDLE_CLASS, FILE_READ_ATTRIBUTES, FILE_WRITE_ATTRIBUTES, FileBasicInfo,
    FileDispositionInfo, FileDispositionInfoEx, SetFileInformationByHandle,
};

use super::SHARED;
use super::patience::{is_error, retry_while};
use crate::exec::removal::read_only::{AfterDenial, choose_after_denial};
use crate::platform::{describe_open_file, reopen};

pub fn remove_open_entry(entry: &File) -> io::Result<()> {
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
    match set_information(entry, FileDispositionInfoEx, &at_once_even_if_read_only) {
        Err(error)
            if not_known_by_the_filesystem
                .iter()
                .any(|code| is_error(&error, *code)) =>
        {
            delete_when_closed(entry)
        }
        outcome => outcome,
    }
}

fn delete_when_closed(entry: &File) -> io::Result<()> {
    match mark_for_deletion_when_closed(entry) {
        Err(denial) if is_error(&denial, ERROR_ACCESS_DENIED) => {
            delete_despite_read_only(entry, denial)
        }
        outcome => outcome,
    }
}

fn delete_despite_read_only(entry: &File, denial: io::Error) -> io::Result<()> {
    let editable = reopen(entry, FILE_READ_ATTRIBUTES | FILE_WRITE_ATTRIBUTES, SHARED)?;
    let attributes = editable.metadata()?.file_attributes();
    let is_read_only = attributes & FILE_ATTRIBUTE_READONLY.0 != 0;
    match choose_after_denial(is_read_only, describe_open_file(&editable)?.links) {
        AfterDenial::Report => return Err(denial),
        AfterDenial::LeaveSharedFile => {
            return Err(io::Error::other(
                "it is read-only and has other names, which would lose this protection",
            ));
        }
        AfterDenial::ClearReadOnly => {}
    }
    set_attributes(&editable, attributes & !FILE_ATTRIBUTE_READONLY.0)?;
    mark_for_deletion_when_closed(entry).or_else(|error| {
        set_attributes(&editable, attributes)?;
        Err(error)
    })
}

fn mark_for_deletion_when_closed(entry: &File) -> io::Result<()> {
    let when_closed = FILE_DISPOSITION_INFO { DeleteFile: 1 };
    set_information(entry, FileDispositionInfo, &when_closed)
}

fn set_attributes(entry: &File, attributes: u32) -> io::Result<()> {
    let none_left = attributes == 0;
    let information = FILE_BASIC_INFO {
        FileAttributes: if none_left {
            FILE_ATTRIBUTE_NORMAL.0
        } else {
            attributes
        },
        ..Default::default()
    };
    set_information(entry, FileBasicInfo, &information)
}

#[allow(
    clippy::disallowed_methods,
    reason = "removes an entry held open, reached from an item the gate has cleared"
)]
fn set_information<Information>(
    entry: &File,
    class: FILE_INFO_BY_HANDLE_CLASS,
    information: &Information,
) -> io::Result<()> {
    unsafe {
        SetFileInformationByHandle(
            HANDLE(entry.as_raw_handle()),
            class,
            (&raw const *information).cast(),
            size_of::<Information>() as u32,
        )
    }?;
    Ok(())
}

#[cfg(test)]
mod tests;
