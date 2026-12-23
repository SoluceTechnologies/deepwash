use std::io;

use windows::Win32::Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives};
use windows::Win32::System::WindowsProgramming::DRIVE_REMOTE;
use windows::core::HSTRING;

use super::volumes::{list_mount_folders, list_volumes};
use crate::platform::mounts::Mount;

pub fn read_mounts() -> io::Result<Vec<Mount>> {
    let mut mounts = list_drives()?;
    for volume in list_volumes()? {
        for path in list_mount_folders(&volume)? {
            mounts.push(Mount {
                path,
                is_remote: false,
            });
        }
    }
    Ok(mounts)
}

fn list_drives() -> io::Result<Vec<Mount>> {
    let present_letters = unsafe { GetLogicalDrives() };
    if present_letters == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(('A'..='Z')
        .enumerate()
        .filter(|(position, _)| present_letters & (1 << position) != 0)
        .map(|(_, letter)| describe_drive(letter))
        .collect())
}

fn describe_drive(letter: char) -> Mount {
    let root = format!(r"{letter}:\");
    let drive_type = unsafe { GetDriveTypeW(&HSTRING::from(&root)) };
    Mount {
        path: root.into(),
        is_remote: drive_type == DRIVE_REMOTE,
    }
}
