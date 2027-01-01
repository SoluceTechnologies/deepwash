use std::ffi::OsString;
use std::fs;
use std::io;

use super::folder::Folder;
use crate::platform::{DirEntryMeta, Kind, Mounts, metadata, read_dir_meta};

const LISTING_ASKS_EACH_ENTRY: bool = cfg!(unix);

pub enum Listed {
    Entry(DirEntryMeta),
    MountPoint(OsString),
    Unreadable(io::Error),
}

pub fn list_folder(
    folder: &Folder,
    mounts: &Mounts,
    each: &mut impl FnMut(Listed),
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
    each: &mut impl FnMut(Listed),
) -> io::Result<()> {
    read_dir_meta(&folder.path, &mut |entry| {
        each(match entry {
            Ok(entry) if folder.is_mount_point(&entry.name, mounts) => {
                Listed::MountPoint(entry.name)
            }
            Ok(entry) => Listed::Entry(entry),
            Err(error) => Listed::Unreadable(error),
        });
    })
}

pub fn describe_mount_point(folder: &Folder, name: OsString, mounts: &Mounts) -> DirEntryMeta {
    let place = folder.path.join(&name);
    if !mounts.is_known_as_remote(&place)
        && let Ok(meta) = metadata(&place)
        && meta.kind == Kind::File
    {
        return DirEntryMeta { name, meta };
    }
    DirEntryMeta::of_a_mount_point(name)
}

fn list_names_first(
    folder: &Folder,
    mounts: &Mounts,
    each: &mut impl FnMut(Listed),
) -> io::Result<()> {
    if metadata(&folder.path)?.kind != Kind::Dir {
        return Err(io::ErrorKind::NotADirectory.into());
    }
    for entry in fs::read_dir(&folder.path)? {
        let name = match entry {
            Ok(entry) => entry.file_name(),
            Err(error) => {
                each(Listed::Unreadable(error));
                continue;
            }
        };
        if folder.is_mount_point(&name, mounts) {
            each(Listed::MountPoint(name));
            continue;
        }
        each(match metadata(&folder.path.join(&name)) {
            Ok(meta) => Listed::Entry(DirEntryMeta { name, meta }),
            Err(error) => Listed::Unreadable(error),
        });
    }
    Ok(())
}
