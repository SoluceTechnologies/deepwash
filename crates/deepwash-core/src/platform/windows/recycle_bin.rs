use std::io;
use std::path::{Path, PathBuf};

use windows::Win32::Foundation::MAX_PATH;
use windows::Win32::Storage::FileSystem::{GetDriveTypeW, GetVolumePathNameW};
use windows::Win32::UI::Shell::{SHQUERYRBINFO, SHQueryRecycleBinW};
use windows::core::HSTRING;

const FIXED_DISK: u32 = 3;
const FOLDER_OF_THE_BINS: &str = "$Recycle.Bin";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BinContents {
    pub items: u64,
    pub bytes: u64,
}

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

pub fn measure_recycle_bin(disk: &Path) -> io::Result<BinContents> {
    let mut answer = SHQUERYRBINFO {
        cbSize: size_of::<SHQUERYRBINFO>() as u32,
        ..Default::default()
    };
    unsafe { SHQueryRecycleBinW(&HSTRING::from(disk), &raw mut answer) }?;
    Ok(BinContents {
        items: u64::try_from(answer.i64NumItems).unwrap_or_default(),
        bytes: u64::try_from(answer.i64Size).unwrap_or_default(),
    })
}
