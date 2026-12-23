use std::io;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rustix::fs::{FileType, Stat};

use super::metadata::{BLOCK_BYTES, is_my_identifier, keep_recorded_creation};
use crate::model::FileIdentity;
use crate::platform::{Kind, Meta};

pub fn describe_status(status: &Stat) -> io::Result<Meta> {
    let created = to_system_time(status.st_birthtime, status.st_birthtime_nsec);
    let modified = to_system_time(status.st_mtime, status.st_mtime_nsec);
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
        owner_is_me: Some(is_my_identifier(status.st_uid)),
    })
}

pub fn to_system_time(seconds: i64, nanoseconds: i64) -> Option<SystemTime> {
    let whole_seconds = Duration::from_secs(seconds.unsigned_abs());
    let start = if seconds < 0 {
        UNIX_EPOCH.checked_sub(whole_seconds)
    } else {
        UNIX_EPOCH.checked_add(whole_seconds)
    };
    start?.checked_add(Duration::from_nanos(u64::try_from(nanoseconds).ok()?))
}

fn classify(file_type: FileType) -> Kind {
    match file_type {
        FileType::RegularFile => Kind::File,
        FileType::Directory => Kind::Dir,
        FileType::Symlink => Kind::Symlink,
        _ => Kind::Other,
    }
}
