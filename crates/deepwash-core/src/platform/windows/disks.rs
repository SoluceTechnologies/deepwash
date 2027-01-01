use std::io;
use std::path::Path;

use windows::Win32::Storage::FileSystem::GetDriveTypeW;
use windows::Win32::System::WindowsProgramming::{
    DRIVE_CDROM, DRIVE_FIXED, DRIVE_NO_ROOT_DIR, DRIVE_RAMDISK, DRIVE_REMOVABLE,
};
use windows::core::HSTRING;

use super::mounts::list_drives;
use super::volumes::{VolumeName, list_mount_folders, list_volumes};
use crate::platform::disks::DiskList;
use crate::platform::lettered_disks::{Volume, choose_lettered_disks};

pub fn read_disks() -> io::Result<DiskList> {
    let letters = list_drives()?;
    let volumes = list_volumes().map_or_else(
        |_| vec![Volume::unread()],
        |volumes| volumes.iter().map(describe_volume).collect(),
    );
    let is_remote = |place: &Path| judge_drive(ask_drive_type(place));
    Ok(choose_lettered_disks(volumes, letters, is_remote))
}

fn describe_volume(name: &VolumeName) -> Volume {
    let text = String::from_utf16_lossy(name);
    Volume {
        name: text.trim_end_matches('\0').into(),
        places: list_mount_folders(name).ok(),
    }
}

fn ask_drive_type(place: &Path) -> u32 {
    unsafe { GetDriveTypeW(&HSTRING::from(place)) }
}

fn judge_drive(kind: u32) -> Option<bool> {
    match kind {
        DRIVE_CDROM | DRIVE_NO_ROOT_DIR => None,
        DRIVE_FIXED | DRIVE_REMOVABLE | DRIVE_RAMDISK => Some(false),
        _ => Some(true),
    }
}

#[cfg(test)]
mod tests;
