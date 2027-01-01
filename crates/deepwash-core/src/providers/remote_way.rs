use std::cell::Cell;
use std::io;
use std::path::{Path, PathBuf};

use crate::platform::Mounts;
use crate::safety::walk_through_links;

type LinkReader<'a> = &'a dyn Fn(&Path) -> io::Result<Option<PathBuf>>;

pub fn find_remote_on_the_way(
    path: &Path,
    start: &Path,
    mounts: &Mounts,
    read_link: LinkReader,
) -> Option<PathBuf> {
    if !mounts.hold_a_remote_one_beyond(start) {
        return None;
    }
    let found = Cell::new(None);
    let _ = walk_through_links(path, &|entered| {
        if let Some(mount) = mounts.find_remote_around(entered, start) {
            found.set(Some(mount.to_path_buf()));
            return Err(io::ErrorKind::CrossesDevices.into());
        }
        read_link(entered)
    });
    found.take()
}
