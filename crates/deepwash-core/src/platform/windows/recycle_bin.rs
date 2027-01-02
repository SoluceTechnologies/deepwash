use std::path::{Path, PathBuf};

use windows::Win32::Foundation::MAX_PATH;
use windows::Win32::Storage::FileSystem::{GetDriveTypeW, GetVolumePathNameW};
use windows::core::HSTRING;

const FIXED_DISK: u32 = 3;
const FOLDER_OF_THE_BINS: &str = "$Recycle.Bin";

pub fn find_recycle_bin(home: &Path) -> Option<PathBuf> {
    let disk = home.ancestors().last()?;
    is_on_a_fixed_disk(disk).then(|| disk.join(FOLDER_OF_THE_BINS))
}

pub fn is_on_a_fixed_disk(path: &Path) -> bool {
    let mut top = [0; MAX_PATH as usize];
    let found = unsafe { GetVolumePathNameW(&HSTRING::from(path), &mut top) };
    let length = top.iter().position(|letter| *letter == 0);
    let Some(top) = length.and_then(|length| top.get(..length)) else {
        return false;
    };
    found.is_ok() && unsafe { GetDriveTypeW(&HSTRING::from_wide(top)) } == FIXED_DISK
}
