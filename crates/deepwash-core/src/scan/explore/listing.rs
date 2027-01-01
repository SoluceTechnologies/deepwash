use std::ffi::OsString;
use std::fs;
use std::io;

use crate::platform::{DirEntryMeta, Kind, Mounts, metadata, read_dir_meta};
use crate::scan::folder::Folder;

pub enum Listed {
    Entry(DirEntryMeta),
    MountPoint(OsString),
    Unreadable,
}

pub fn list_folder(
    folder: &Folder,
    mounts: &Mounts,
    each: &mut dyn FnMut(Listed),
) -> io::Result<()> {
    if folder.has_mount_below() {
        return list_without_asking_mounts(folder, mounts, each);
    }
    read_dir_meta(&folder.path, &mut |entry| {
        each(entry.map_or(Listed::Unreadable, Listed::Entry));
    })
}

fn list_without_asking_mounts(
    folder: &Folder,
    mounts: &Mounts,
    each: &mut dyn FnMut(Listed),
) -> io::Result<()> {
    if metadata(&folder.path)?.kind != Kind::Dir {
        return Err(io::ErrorKind::NotADirectory.into());
    }
    for entry in fs::read_dir(&folder.path)? {
        let Ok(entry) = entry else {
            each(Listed::Unreadable);
            continue;
        };
        let name = entry.file_name();
        if folder.is_mount_point(&name, mounts) {
            each(Listed::MountPoint(name));
            continue;
        }
        each(match metadata(&folder.path.join(&name)) {
            Ok(meta) => Listed::Entry(DirEntryMeta { name, meta }),
            Err(_) => Listed::Unreadable,
        });
    }
    Ok(())
}
