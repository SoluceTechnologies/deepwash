use std::ffi::OsString;
use std::io;
use std::os::unix::ffi::OsStringExt;

use super::mounts::{describe_mount, list_all_filesystems, read_text};
use crate::platform::disks::DiskList;
use crate::platform::mounted_volumes::{MountedVolume, choose_disks};

const HIDDEN_FROM_PEOPLE: u32 = libc::MNT_DONTBROWSE as u32;
const READ_ONLY: u32 = libc::MNT_RDONLY as u32;
const MOUNTED_WHEN_NEEDED: &[u8] = b"autofs";

pub fn read_disks() -> io::Result<DiskList> {
    let filesystems = list_all_filesystems()?;
    let volumes: Vec<MountedVolume> = filesystems.iter().map(describe_volume).collect();
    Ok(DiskList::of_all(choose_disks(&volumes)))
}

fn describe_volume(filesystem: &libc::statfs) -> MountedVolume {
    let mount = describe_mount(filesystem);
    MountedVolume {
        place: mount.path,
        source: OsString::from_vec(read_text(&filesystem.f_mntfromname)).into(),
        is_remote: mount.is_known_as_remote,
        is_read_only: filesystem.f_flags & READ_ONLY != 0,
        is_hidden_from_people: filesystem.f_flags & HIDDEN_FROM_PEOPLE != 0,
        is_mounted_when_needed: read_text(&filesystem.f_fstypename) == MOUNTED_WHEN_NEEDED,
    }
}
