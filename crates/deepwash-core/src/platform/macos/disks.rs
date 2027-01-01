use std::ffi::OsString;
use std::io;
use std::os::unix::ffi::OsStringExt;
use std::path::{Path, PathBuf};

use super::mounts::{describe_mount, list_all_filesystems, read_text};
use crate::platform::disks::{DiskMount, mark_disks_behind_servers};

const HIDDEN_FROM_PEOPLE: u32 = libc::MNT_DONTBROWSE as u32;
const READ_ONLY: u32 = libc::MNT_RDONLY as u32;
const DEVICES: &str = "/dev";
const MOUNTED_WHEN_NEEDED: &[u8] = b"autofs";

pub fn read_disks() -> io::Result<Vec<DiskMount>> {
    let filesystems = list_all_filesystems()?;
    let mut disks: Vec<DiskMount> = filesystems.iter().filter_map(describe_disk).collect();
    let servers: Vec<PathBuf> = filesystems
        .iter()
        .filter(|filesystem| !is_mounted_when_needed(filesystem))
        .map(describe_mount)
        .filter(|mount| mount.is_known_as_remote)
        .map(|mount| mount.path)
        .collect();
    mark_disks_behind_servers(&mut disks, &servers);
    Ok(disks)
}

fn describe_disk(filesystem: &libc::statfs) -> Option<DiskMount> {
    let mount = describe_mount(filesystem);
    let source = PathBuf::from(OsString::from_vec(read_text(&filesystem.f_mntfromname)));
    let is_root = mount.path == Path::new("/");
    let has_flag = |flag: u32| filesystem.f_flags & flag != 0;
    let is_usual = is_root || !has_flag(READ_ONLY) && source.starts_with(DEVICES);
    let is_listed = mount.is_known_as_remote || is_usual;
    if !is_listed || has_flag(HIDDEN_FROM_PEOPLE) || is_mounted_when_needed(filesystem) {
        return None;
    }
    Some(DiskMount {
        place: mount.path,
        disk: source.to_string_lossy().into_owned(),
        is_remote: mount.is_known_as_remote,
    })
}

fn is_mounted_when_needed(filesystem: &libc::statfs) -> bool {
    read_text(&filesystem.f_fstypename) == MOUNTED_WHEN_NEEDED
}
