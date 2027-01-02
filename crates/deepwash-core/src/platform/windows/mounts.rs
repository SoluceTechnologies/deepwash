use std::io;
use std::path::PathBuf;

use windows::Win32::Storage::FileSystem::GetLogicalDrives;

use super::volumes::{list_mount_folders, list_volumes};
use crate::platform::mounts::Mount;

pub fn read_mounts() -> io::Result<Vec<Mount>> {
    let mut mounts = list_drives()?;
    for volume in list_volumes()? {
        mounts.extend(list_mount_folders(&volume)?);
    }
    let mounts = mounts.into_iter().map(|path| Mount {
        path,
        is_known_as_remote: false,
        is_automount: false,
        shown: None,
    });
    Ok(mounts.collect())
}

pub(super) fn list_drives() -> io::Result<Vec<PathBuf>> {
    let present_letters = unsafe { GetLogicalDrives() };
    if present_letters == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(('A'..='Z')
        .enumerate()
        .filter(|(position, _)| present_letters & (1 << position) != 0)
        .map(|(_, letter)| format!(r"{letter}:\").into())
        .collect())
}
