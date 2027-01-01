use std::ffi::OsString;
use std::fs;
use std::io;

use crate::platform::{DirEntryMeta, Kind, Mounts, metadata, read_dir_meta};
use crate::scan::folder::Folder;

const LISTING_ASKS_EACH_ENTRY: bool = cfg!(unix);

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
    if LISTING_ASKS_EACH_ENTRY && folder.has_mount_below() {
        list_names_first(folder, mounts, each)
    } else {
        list_at_once(folder, mounts, each)
    }
}

pub fn list_at_once(
    folder: &Folder,
    mounts: &Mounts,
    each: &mut dyn FnMut(Listed),
) -> io::Result<()> {
    read_dir_meta(&folder.path, &mut |entry| {
        each(match entry {
            Ok(entry) if folder.is_mount_point(&entry.name, mounts) => {
                Listed::MountPoint(entry.name)
            }
            Ok(entry) => Listed::Entry(entry),
            Err(_) => Listed::Unreadable,
        });
    })
}

fn list_names_first(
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
