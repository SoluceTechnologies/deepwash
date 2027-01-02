use std::fs;
use std::io;
use std::os::fd::AsFd;

use rustix::fs::{AtFlags, FileType, Statx, StatxFlags, StatxTimestamp, makedev, statx};
use rustix::io::Errno;
use rustix::path::Arg;

use crate::model::FileIdentity;
use crate::platform::unix::{
    BLOCK_BYTES, describe, is_my_identifier, keep_recorded_creation, to_system_time,
};
use crate::platform::{Kind, Meta};

pub fn describe_at(
    folder: impl AsFd,
    name: impl Arg,
    flags: AtFlags,
    ask_an_older_kernel: impl FnOnce() -> io::Result<fs::Metadata>,
) -> io::Result<Meta> {
    let wanted = StatxFlags::BASIC_STATS | StatxFlags::BTIME;
    match statx(folder, name, flags, wanted) {
        Ok(status) => describe_status(&status),
        Err(Errno::NOSYS) => describe(&ask_an_older_kernel()?),
        Err(error) => Err(error.into()),
    }
}

fn describe_status(status: &Statx) -> io::Result<Meta> {
    let tells_creation = status.stx_mask & StatxFlags::BTIME.bits() != 0;
    let created = tells_creation.then(|| read_moment(&status.stx_btime));
    Ok(Meta {
        identity: FileIdentity {
            volume: makedev(status.stx_dev_major, status.stx_dev_minor),
            file: status.stx_ino.into(),
            created: created.flatten().and_then(keep_recorded_creation),
        },
        kind: classify(FileType::from_raw_mode(status.stx_mode.into())),
        allocated: Some(status.stx_blocks.saturating_mul(BLOCK_BYTES)),
        len: status.stx_size,
        links: Some(status.stx_nlink.into()),
        modified: read_moment(&status.stx_mtime).ok_or(io::ErrorKind::InvalidData)?,
        status_changed: read_moment(&status.stx_ctime),
        owner_is_me: Some(is_my_identifier(status.stx_uid)),
    })
}

fn read_moment(moment: &StatxTimestamp) -> Option<std::time::SystemTime> {
    to_system_time(moment.tv_sec, moment.tv_nsec.into())
}

fn classify(file_type: FileType) -> Kind {
    match file_type {
        FileType::RegularFile => Kind::File,
        FileType::Directory => Kind::Dir,
        FileType::Symlink => Kind::Symlink,
        _ => Kind::Other,
    }
}
