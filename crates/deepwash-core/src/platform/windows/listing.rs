use std::ffi::OsString;
use std::fs::File;
use std::io;
use std::mem::offset_of;
use std::os::windows::ffi::OsStringExt;
use std::path::Path;

use windows::Win32::Foundation::ERROR_NO_MORE_FILES;
use windows::Win32::Storage::FileSystem::{
    FILE_ID_EXTD_DIR_INFO, FILE_INFO_BY_HANDLE_CLASS, FILE_LIST_DIRECTORY, FILE_READ_ATTRIBUTES,
    FileIdExtdDirectoryInfo, FileIdExtdDirectoryRestartInfo, GetFileInformationByHandleEx,
};

use super::handle::{borrow_handle, open_without_following};
use super::identity::identify;
use super::information::{read_basic_information, read_identifiers, read_kind};
use super::reparse::classify;
use super::times::to_system_time;
use crate::platform::{DirEntryMeta, Kind, Meta};

const BUFFER_BYTES: usize = 64 * 1024;
const NAME_OFFSET: usize = offset_of!(FILE_ID_EXTD_DIR_INFO, FileName);

#[repr(C, align(8))]
struct ListingBuffer([u8; BUFFER_BYTES]);

struct ListedEntry {
    name: OsString,
    details: FILE_ID_EXTD_DIR_INFO,
}

pub fn read_dir_meta(
    folder: &Path,
    each: &mut dyn FnMut(io::Result<DirEntryMeta>),
) -> io::Result<()> {
    list_open_folder(&open_folder(folder)?, each)
}

pub fn list_open_folder(
    folder: &File,
    each: &mut dyn FnMut(io::Result<DirEntryMeta>),
) -> io::Result<()> {
    let volume = read_identifiers(folder)?.VolumeSerialNumber;
    let mut buffer = Box::new(ListingBuffer([0; BUFFER_BYTES]));
    let mut from = FileIdExtdDirectoryRestartInfo;
    while read_next_entries(folder, from, &mut buffer)? {
        from = FileIdExtdDirectoryInfo;
        for entry in parse_entries(&buffer.0).ok_or_else(damaged_listing_error)? {
            if entry.name != "." && entry.name != ".." {
                each(describe_entry(entry, volume));
            }
        }
    }
    Ok(())
}

fn open_folder(folder: &Path) -> io::Result<File> {
    let opened_folder = open_without_following(folder, FILE_LIST_DIRECTORY | FILE_READ_ATTRIBUTES)?;
    let attributes = read_basic_information(&opened_folder)?.FileAttributes;
    if read_kind(&opened_folder, attributes)? == Kind::Dir {
        Ok(opened_folder)
    } else {
        Err(io::ErrorKind::NotADirectory.into())
    }
}

fn read_next_entries(
    folder: &File,
    from: FILE_INFO_BY_HANDLE_CLASS,
    buffer: &mut ListingBuffer,
) -> io::Result<bool> {
    let outcome = unsafe {
        GetFileInformationByHandleEx(
            borrow_handle(folder),
            from,
            (&raw mut *buffer).cast(),
            BUFFER_BYTES as u32,
        )
    };
    match outcome {
        Ok(()) => Ok(true),
        Err(error) if error.code() == ERROR_NO_MORE_FILES.to_hresult() => Ok(false),
        Err(error) => Err(error.into()),
    }
}

fn parse_entries(buffer: &[u8]) -> Option<Vec<ListedEntry>> {
    let mut entries = Vec::new();
    let mut remaining = buffer;
    loop {
        let details = copy_details(remaining.first_chunk()?);
        let name_bytes = remaining
            .get(NAME_OFFSET..)?
            .get(..details.FileNameLength as usize)?;
        entries.push(ListedEntry {
            name: decode_name(name_bytes),
            details,
        });
        if details.NextEntryOffset == 0 {
            return Some(entries);
        }
        remaining = remaining.get(details.NextEntryOffset as usize..)?;
    }
}

fn copy_details(bytes: &[u8; NAME_OFFSET]) -> FILE_ID_EXTD_DIR_INFO {
    let mut details = FILE_ID_EXTD_DIR_INFO::default();
    unsafe {
        bytes
            .as_ptr()
            .copy_to_nonoverlapping((&raw mut details).cast(), NAME_OFFSET);
    }
    details
}

fn decode_name(bytes: &[u8]) -> OsString {
    let (characters, _) = bytes.as_chunks();
    let characters: Vec<u16> = characters
        .iter()
        .map(|character| u16::from_le_bytes(*character))
        .collect();
    OsString::from_wide(&characters)
}

fn describe_entry(entry: ListedEntry, volume: u64) -> io::Result<DirEntryMeta> {
    let ListedEntry { name, details } = entry;
    Ok(DirEntryMeta {
        name,
        meta: Meta {
            identity: identify(volume, details.FileId, details.CreationTime)?,
            kind: classify(details.FileAttributes, details.ReparsePointTag),
            allocated: u64::try_from(details.AllocationSize).ok(),
            len: details.EndOfFile.cast_unsigned(),
            links: None,
            modified: to_system_time(details.LastWriteTime),
            status_changed: None,
            owner_is_me: None,
        },
    })
}

fn damaged_listing_error() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "the system returned a damaged folder listing",
    )
}

#[cfg(test)]
#[allow(
    clippy::disallowed_methods,
    reason = "only a system command can create a junction"
)]
mod tests;
