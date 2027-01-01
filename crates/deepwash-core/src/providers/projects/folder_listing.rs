use std::io;
use std::path::Path;

use crate::platform::{DirEntryMeta, Mounts};
use crate::scan::{Folder, Listed, describe_mount_point, list_folder as list_beside_mounts};

pub fn list_folder(folder: &Path, mounts: &Mounts) -> io::Result<Vec<DirEntryMeta>> {
    let mut entries = Vec::new();
    let mut first_error = None;
    let folder = Folder::start(folder.to_path_buf(), mounts);
    list_beside_mounts(&folder, mounts, &mut |listed| match listed {
        Listed::Entry(entry) => entries.push(entry),
        Listed::MountPoint(name) => entries.push(describe_mount_point(&folder, name, mounts)),
        Listed::Unreadable(error) if error.kind() == io::ErrorKind::NotFound => {}
        Listed::Unreadable(error) => first_error = first_error.take().or(Some(error)),
    })?;
    first_error.map_or(Ok(entries), Err)
}
