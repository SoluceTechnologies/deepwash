use std::io;
use std::path::{Path, PathBuf};

use windows::Win32::Storage::FileSystem::GetDriveTypeW;
use windows::Win32::System::WindowsProgramming::{
    DRIVE_CDROM, DRIVE_FIXED, DRIVE_NO_ROOT_DIR, DRIVE_RAMDISK, DRIVE_REMOVABLE,
};
use windows::core::HSTRING;

use super::mounts::list_drives;
use super::volumes::{list_mount_folders, list_volumes};
use crate::platform::disks::DiskMount;

pub fn read_disks() -> io::Result<Vec<DiskMount>> {
    let mut disks = Vec::new();
    for volume in list_volumes()? {
        let name = String::from_utf16_lossy(&volume);
        let name = name.trim_end_matches('\0');
        let places = list_mount_folders(&volume)?;
        disks.extend(
            places
                .into_iter()
                .filter_map(|place| describe_disk(place, name)),
        );
    }
    for drive in list_drives()? {
        let belongs_to_a_volume = disks.iter().any(|disk| disk.place == drive);
        if !belongs_to_a_volume && may_lead_to_a_server(ask_drive_type(&drive)) {
            let name = drive.to_string_lossy().into_owned();
            disks.extend(describe_disk(drive, &name));
        }
    }
    Ok(disks)
}

fn describe_disk(place: PathBuf, disk: &str) -> Option<DiskMount> {
    Some(DiskMount {
        is_remote: judge_drive(ask_drive_type(&place))?,
        place,
        disk: disk.into(),
    })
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

fn may_lead_to_a_server(kind: u32) -> bool {
    judge_drive(kind) == Some(true)
}

#[cfg(test)]
mod tests;
