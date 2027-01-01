use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::io;
use std::os::unix::ffi::OsStringExt;
use std::path::{Path, PathBuf};

use super::mounts::{MOUNT_TABLE, is_remote_filesystem, restore_escaped_bytes};
use crate::platform::disks::{DiskMount, mark_disks_behind_servers};

const MOUNT_POINT_FIELD: usize = 4;
const END_OF_OPTIONAL_FIELDS: &[u8] = b"-";
const MOUNTED_WHEN_NEEDED: &[u8] = b"autofs";
const DEVICES: &str = "/dev";

struct MountLine {
    place: PathBuf,
    is_read_only: bool,
    filesystem: Vec<u8>,
    source: PathBuf,
}

pub fn read_disks() -> io::Result<Vec<DiskMount>> {
    let table = fs::read(MOUNT_TABLE)?;
    Ok(list_disks(&table, |link| fs::read_link(link).ok()))
}

fn list_disks(table: &[u8], follow: impl Fn(&Path) -> Option<PathBuf>) -> Vec<DiskMount> {
    let lines = table.split(|byte| *byte == b'\n');
    let last_at_each_place: BTreeMap<PathBuf, MountLine> = lines
        .filter_map(MountLine::parse)
        .map(|line| (line.place.clone(), line))
        .collect();
    let mut servers = Vec::new();
    let mut disks = Vec::new();
    for (place, line) in last_at_each_place {
        if line.is_remote() {
            servers.push(place);
        }
        disks.extend(line.describe_disk(&follow));
    }
    mark_disks_behind_servers(&mut disks, &servers);
    disks
}

impl MountLine {
    fn parse(line: &[u8]) -> Option<Self> {
        let to_path = |field| PathBuf::from(OsString::from_vec(restore_escaped_bytes(field)));
        let mut fields = line.split(|byte| *byte == b' ').skip(MOUNT_POINT_FIELD);
        let place = to_path(fields.next()?);
        let mut options = fields.next()?.split(|byte| *byte == b',');
        fields.find(|field| *field == END_OF_OPTIONAL_FIELDS)?;
        Some(Self {
            place,
            is_read_only: options.any(|option| option == b"ro"),
            filesystem: fields.next()?.to_vec(),
            source: to_path(fields.next()?),
        })
    }

    fn is_remote(&self) -> bool {
        is_remote_filesystem(&self.filesystem) && self.filesystem != MOUNTED_WHEN_NEEDED
    }

    fn describe_disk(self, follow: impl Fn(&Path) -> Option<PathBuf>) -> Option<DiskMount> {
        let is_remote = self.is_remote();
        let disk = if is_remote {
            self.name_server()
        } else {
            self.name_local_disk(follow)
        };
        Some(DiskMount {
            disk: disk?,
            place: self.place,
            is_remote,
        })
    }

    fn name_server(&self) -> Option<String> {
        let source = self.source.to_string_lossy().into_owned();
        let runs_in_user_space = self.filesystem.starts_with(b"fuse");
        let names_a_server = source.contains(':') || source.starts_with("//");
        (names_a_server || !runs_in_user_space).then_some(source)
    }

    fn name_local_disk(&self, follow: impl Fn(&Path) -> Option<PathBuf>) -> Option<String> {
        if self.is_read_only || self.filesystem == MOUNTED_WHEN_NEEDED {
            return None;
        }
        if self.source.starts_with(DEVICES) {
            let device = follow(&self.source).unwrap_or_else(|| self.source.clone());
            return Some(device.file_name()?.to_string_lossy().into_owned());
        }
        let is_part_of_a_pool = self.filesystem == b"zfs";
        let is_listed = is_part_of_a_pool || self.place == Path::new("/");
        let source = self.source.to_string_lossy();
        let pool = source.split('/').next().unwrap_or_default();
        is_listed.then(|| pool.to_string())
    }
}

#[cfg(test)]
mod tests;
