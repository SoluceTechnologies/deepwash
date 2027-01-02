use std::io;

use rustix::fs::{FileType, Stat};

use super::metadata::{BLOCK_BYTES, is_my_identifier, keep_recorded_creation};
use super::moments::to_system_time;
use crate::model::FileIdentity;
use crate::platform::{Kind, Meta};

pub fn describe_status(status: &Stat) -> io::Result<Meta> {
    let created = to_system_time(status.st_birthtime, status.st_birthtime_nsec);
    let modified = to_system_time(status.st_mtime, status.st_mtime_nsec);
    let status_changed = to_system_time(status.st_ctime, status.st_ctime_nsec);
    Ok(Meta {
        identity: FileIdentity {
            volume: i64::from(status.st_dev).cast_unsigned(),
            file: status.st_ino.into(),
            created: created.and_then(keep_recorded_creation),
        },
        kind: classify(FileType::from_raw_mode(status.st_mode)),
        allocated: u64::try_from(status.st_blocks)
            .ok()
            .map(|blocks| blocks.saturating_mul(BLOCK_BYTES)),
        len: status.st_size.cast_unsigned(),
        links: Some(status.st_nlink.into()),
        modified: modified.ok_or(io::ErrorKind::InvalidData)?,
        status_changed,
        owner_is_me: Some(is_my_identifier(status.st_uid)),
    })
}

fn classify(file_type: FileType) -> Kind {
    match file_type {
        FileType::RegularFile => Kind::File,
        FileType::Directory => Kind::Dir,
        FileType::Symlink => Kind::Symlink,
        _ => Kind::Other,
    }
}
