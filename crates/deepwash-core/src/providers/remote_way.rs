use std::cell::Cell;
use std::io;
use std::path::{Path, PathBuf};

use super::caches::{Disk, RealDisk};
use crate::platform::{Kind, Mounts};
use crate::safety::walk_through_links;

pub fn find_remote_on_the_way(
    path: &Path,
    start: &Path,
    mounts: &Mounts,
    disk: &dyn Disk,
) -> Option<PathBuf> {
    if !mounts.hold_a_remote_one() {
        return None;
    }
    let found = Cell::new(None);
    let _ = walk_through_links(path, &|entered| {
        if !mounts.is_automount_in_use(entered)
            && let Some(mount) = mounts.find_remote_around(entered, start)
        {
            found.set(Some(mount.to_path_buf()));
            return Err(io::ErrorKind::CrossesDevices.into());
        }
        read_link(disk, entered)
    });
    found.take()
}

pub fn leads_to_a_remote_mount(path: &Path, start: &Path, mounts: &Mounts) -> bool {
    find_remote_on_the_way(path, start, mounts, &RealDisk).is_some()
}

pub fn read_link(disk: &dyn Disk, path: &Path) -> io::Result<Option<PathBuf>> {
    match disk.describe(path)?.kind {
        Kind::Symlink => disk.read_link(path).map(Some),
        Kind::File | Kind::Dir | Kind::Other => Ok(None),
    }
}
