use std::fs::{self, File};
use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::sync::LazyLock;
use std::time::{SystemTime, UNIX_EPOCH};

use rustix::process::geteuid;

use super::long_path::{is_too_long_for_one_call, list_folder_in_steps};
use crate::model::FileIdentity;
use crate::platform::paths::remove_trailing_separator;
use crate::platform::{DirEntryMeta, Kind, Meta};

pub(super) const BLOCK_BYTES: u64 = 512;

static EFFECTIVE_USER: LazyLock<u32> = LazyLock::new(|| geteuid().as_raw());

pub fn metadata(path: &Path) -> io::Result<Meta> {
    describe(&fs::symlink_metadata(remove_trailing_separator(path))?)
}

pub fn describe_open_file(file: &File) -> io::Result<Meta> {
    describe(&file.metadata()?)
}

pub fn read_dir_meta(
    folder: &Path,
    each: &mut dyn FnMut(io::Result<DirEntryMeta>),
) -> io::Result<()> {
    if is_too_long_for_one_call(folder) {
        return list_folder_in_steps(folder, each);
    }
    let folder = remove_trailing_separator(folder);
    if !fs::symlink_metadata(&folder)?.is_dir() {
        return Err(io::ErrorKind::NotADirectory.into());
    }
    for entry in fs::read_dir(folder)? {
        each(entry.and_then(|entry| describe_entry(&entry)));
    }
    Ok(())
}

fn describe_entry(entry: &fs::DirEntry) -> io::Result<DirEntryMeta> {
    Ok(DirEntryMeta {
        name: entry.file_name(),
        meta: describe(&entry.metadata()?)?,
    })
}

fn describe(metadata: &fs::Metadata) -> io::Result<Meta> {
    Ok(Meta {
        identity: FileIdentity {
            volume: metadata.dev(),
            file: metadata.ino().into(),
            created: metadata.created().ok().and_then(keep_recorded_creation),
        },
        kind: classify(metadata.file_type()),
        allocated: Some(metadata.blocks().saturating_mul(BLOCK_BYTES)),
        len: metadata.len(),
        links: Some(metadata.nlink()),
        modified: metadata.modified()?,
        owner_is_me: Some(is_my_identifier(metadata.uid())),
    })
}

pub(super) fn is_my_identifier(user: u32) -> bool {
    user == *EFFECTIVE_USER
}

pub(super) fn keep_recorded_creation(created: SystemTime) -> Option<SystemTime> {
    (created > UNIX_EPOCH).then_some(created)
}

fn classify(file_type: fs::FileType) -> Kind {
    if file_type.is_file() {
        Kind::File
    } else if file_type.is_dir() {
        Kind::Dir
    } else if file_type.is_symlink() {
        Kind::Symlink
    } else {
        Kind::Other
    }
}

#[cfg(test)]
mod tests;
