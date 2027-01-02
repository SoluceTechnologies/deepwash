use std::collections::HashSet;
use std::fs;
use std::io;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::Path;
use std::time::Duration;

use rustix::fs::{AtFlags, CWD, Timespec, Timestamps, utimensat};
use rustix::time::{ClockId, clock_gettime};

use crate::layout::OUTSIDE_LINK;

pub fn set_modification_time(path: &Path, seconds: u64) -> io::Result<()> {
    let time = Timespec {
        tv_sec: seconds as _,
        tv_nsec: 0,
    };
    let times = Timestamps {
        last_access: time,
        last_modification: time,
    };
    Ok(utimensat(CWD, path, &times, AtFlags::SYMLINK_NOFOLLOW)?)
}

pub fn read_own_processor_time() -> io::Result<Duration> {
    let time = clock_gettime(ClockId::ProcessCPUTime);
    Duration::try_from(time).map_err(io::Error::other)
}

pub fn add_link_outside_tree(root: &Path) -> io::Result<()> {
    std::os::unix::fs::symlink("/usr", root.join(OUTSIDE_LINK))
}

pub fn make_unreadable(folder: &Path) -> io::Result<()> {
    fs::set_permissions(folder, fs::Permissions::from_mode(0o000))
}

pub fn make_readable(folder: &Path) -> io::Result<()> {
    fs::set_permissions(folder, fs::Permissions::from_mode(0o755))
}

#[derive(Default)]
pub struct SizeCounter {
    allocated_bytes: u64,
    counted_hard_links: HashSet<(u64, u64)>,
}

impl SizeCounter {
    pub fn count_entry(&mut self, metadata: &fs::Metadata) {
        let is_not_yet_counted = metadata.is_dir()
            || metadata.nlink() == 1
            || self
                .counted_hard_links
                .insert((metadata.dev(), metadata.ino()));
        if is_not_yet_counted {
            self.allocated_bytes += metadata.blocks() * 512;
        }
    }

    pub fn total_bytes(&self) -> u64 {
        self.allocated_bytes
    }
}
