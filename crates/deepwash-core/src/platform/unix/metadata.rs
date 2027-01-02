use std::fs::{self, File};
use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::sync::LazyLock;
use std::time::{SystemTime, UNIX_EPOCH};

#[cfg(target_os = "linux")]
use rustix::fs::{AtFlags, CWD};
use rustix::process::geteuid;

use super::moments::to_system_time;
use crate::model::FileIdentity;
#[cfg(target_os = "linux")]
use crate::platform::linux::describe_at;
use crate::platform::paths::remove_trailing_separator;
use crate::platform::{Kind, Meta};

pub const BLOCK_BYTES: u64 = 512;

static EFFECTIVE_USER: LazyLock<u32> = LazyLock::new(|| geteuid().as_raw());

pub fn metadata(path: &Path) -> io::Result<Meta> {
    #[cfg(test)]
    crate::platform::questions::note_question(path);
    describe_path(&remove_trailing_separator(path))
}

#[cfg(target_os = "linux")]
fn describe_path(path: &Path) -> io::Result<Meta> {
    describe_at(CWD, path, AtFlags::SYMLINK_NOFOLLOW, || {
        fs::symlink_metadata(path)
    })
}

#[cfg(target_os = "macos")]
fn describe_path(path: &Path) -> io::Result<Meta> {
    describe(&fs::symlink_metadata(path)?)
}

pub fn can_hold_my_cache(folder: &Path) -> bool {
    metadata(folder).is_ok_and(|found| found.owner_is_me == Some(true))
}

#[cfg(target_os = "linux")]
pub fn describe_open_file(file: &File) -> io::Result<Meta> {
    describe_at(file, "", AtFlags::EMPTY_PATH, || file.metadata())
}

#[cfg(target_os = "macos")]
pub fn describe_open_file(file: &File) -> io::Result<Meta> {
    describe(&file.metadata()?)
}

pub fn describe(metadata: &fs::Metadata) -> io::Result<Meta> {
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
        status_changed: to_system_time(metadata.ctime(), metadata.ctime_nsec()),
        owner_is_me: Some(is_my_identifier(metadata.uid())),
    })
}

pub fn is_my_identifier(user: u32) -> bool {
    user == *EFFECTIVE_USER
}

pub fn keep_recorded_creation(created: SystemTime) -> Option<SystemTime> {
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
#[allow(
    clippy::disallowed_methods,
    reason = "tests make files of a chosen length in their own temporary folder"
)]
mod tests;
