use std::ffi::OsString;
use std::fs;
use std::io;
use std::os::unix::ffi::OsStringExt;
use std::path::PathBuf;

use rustix::fs::makedev;

use super::mount_tree::{MountPoint, MountTree};
use super::mounts::{MOUNT_TABLE, restore_escaped_bytes};
use crate::platform::ServedMount;

const END_OF_OPTIONAL_FIELDS: &[u8] = b"-";
const FILESYSTEMS_OF_ONE_DEVICE: [&[u8]; 6] = [b"nfs", b"nfs4", b"cifs", b"smb3", b"9p", b"fuse"];
const START_OF_A_FUSE_KIND: &[u8] = b"fuse.";

struct MountLine {
    identifier: Vec<u8>,
    parent: Vec<u8>,
    device: u64,
    root: Vec<u8>,
    place: PathBuf,
    is_served: bool,
}

pub fn read_served_mounts() -> io::Result<Vec<ServedMount>> {
    Ok(list_served_mounts(&fs::read(MOUNT_TABLE)?))
}

fn list_served_mounts(table: &[u8]) -> Vec<ServedMount> {
    let lines = table.split(|byte| *byte == b'\n');
    let lines: Vec<MountLine> = lines.filter_map(MountLine::parse).collect();
    let tree = MountTree::new(lines.iter().map(MountLine::describe_point));
    let served = lines.iter().filter(|line| line.is_served);
    let visible = served.filter(|line| tree.is_visible(&line.identifier));
    visible.map(MountLine::describe_mount).collect()
}

impl MountLine {
    fn parse(line: &[u8]) -> Option<Self> {
        let mut fields = line.split(|byte| *byte == b' ');
        let identifier = fields.next()?.to_vec();
        let parent = fields.next()?.to_vec();
        let device = parse_device(fields.next()?)?;
        let root = fields.next()?.to_vec();
        let place = OsString::from_vec(restore_escaped_bytes(fields.next()?));
        fields.find(|field| *field == END_OF_OPTIONAL_FIELDS)?;
        let filesystem = fields.next()?;
        Some(Self {
            identifier,
            parent,
            device,
            root,
            place: place.into(),
            is_served: FILESYSTEMS_OF_ONE_DEVICE.contains(&filesystem)
                || filesystem.starts_with(START_OF_A_FUSE_KIND),
        })
    }

    fn describe_point(&self) -> MountPoint<'_> {
        MountPoint {
            identifier: &self.identifier,
            parent: &self.parent,
            place: &self.place,
        }
    }

    fn describe_mount(&self) -> ServedMount {
        ServedMount {
            place: self.place.clone(),
            device: self.device,
            identity: [&self.identifier, &self.parent, &self.root].map(Clone::clone),
        }
    }
}

fn parse_device(field: &[u8]) -> Option<u64> {
    let (major, minor) = str::from_utf8(field).ok()?.split_once(':')?;
    Some(makedev(major.parse().ok()?, minor.parse().ok()?))
}

#[cfg(test)]
mod tests;
