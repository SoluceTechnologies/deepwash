use std::fs::File;
use std::io;
use std::path::Path;

use windows::Win32::Storage::FileSystem::{FILE_READ_ATTRIBUTES, READ_CONTROL};

use super::handle::open_without_following;
use super::identity::identify;
use super::information::{
    read_basic_information, read_identifiers, read_kind, read_standard_information,
};
use super::owner::{is_owned_by_me, is_owned_by_the_system};
use super::times::to_system_time;
use crate::platform::Meta;

pub fn metadata(path: &Path) -> io::Result<Meta> {
    #[cfg(test)]
    crate::platform::questions::note_question(path);
    let file = open_without_following(path, FILE_READ_ATTRIBUTES | READ_CONTROL)
        .or_else(|_| open_without_following(path, FILE_READ_ATTRIBUTES))?;
    Ok(Meta {
        owner_is_me: is_owned_by_me(&file),
        ..describe_open_file(&file)?
    })
}

pub fn can_hold_my_cache(folder: &Path) -> bool {
    let opened = open_without_following(folder, FILE_READ_ATTRIBUTES | READ_CONTROL);
    opened.is_ok_and(|folder| {
        is_owned_by_me(&folder) == Some(true) || is_owned_by_the_system(&folder) == Some(true)
    })
}

pub fn is_a_file_of_the_system(path: &Path) -> bool {
    let opened = open_without_following(path, FILE_READ_ATTRIBUTES | READ_CONTROL);
    opened.is_ok_and(|file| is_owned_by_the_system(&file) == Some(true))
}

pub fn describe_open_file(file: &File) -> io::Result<Meta> {
    let basic = read_basic_information(file)?;
    let standard = read_standard_information(file)?;
    let identifiers = read_identifiers(file)?;
    Ok(Meta {
        identity: identify(
            identifiers.VolumeSerialNumber,
            identifiers.FileId,
            basic.CreationTime,
        )?,
        kind: read_kind(file, basic.FileAttributes)?,
        allocated: u64::try_from(standard.AllocationSize).ok(),
        len: standard.EndOfFile.cast_unsigned(),
        links: Some(standard.NumberOfLinks.into()),
        modified: to_system_time(basic.LastWriteTime),
        status_changed: None,
        owner_is_me: None,
    })
}
