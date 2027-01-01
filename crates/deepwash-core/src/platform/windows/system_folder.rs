use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;

use windows::Win32::System::SystemInformation::GetSystemWindowsDirectoryW;

const LONGEST_PATH: usize = 1_024;

pub fn find_windows_folder() -> Option<PathBuf> {
    let mut characters = [0; LONGEST_PATH];
    let length = unsafe { GetSystemWindowsDirectoryW(Some(&mut characters)) } as usize;
    let characters = characters.get(..length).filter(|found| !found.is_empty())?;
    Some(OsString::from_wide(characters).into())
}
