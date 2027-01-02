use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;

use windows::Win32::Security::{TOKEN_ELEVATION, TokenElevation};
use windows::Win32::System::SystemInformation::GetSystemWindowsDirectoryW;

use super::owner::{open_process_token, read_token_information};

const LONGEST_FOLDER: usize = 1_024;

pub fn is_root_user() -> bool {
    false
}

pub fn is_elevated_by_sudo() -> bool {
    false
}

pub fn is_elevated() -> bool {
    let Some(token) = open_process_token() else {
        return false;
    };
    read_token_information(&token, TokenElevation).is_some_and(|answer| {
        let elevation = unsafe { answer.as_ptr().cast::<TOKEN_ELEVATION>().read() };
        elevation.TokenIsElevated != 0
    })
}

pub fn find_system_folder() -> Option<PathBuf> {
    let mut letters = [0; LONGEST_FOLDER];
    let length = unsafe { GetSystemWindowsDirectoryW(Some(&mut letters)) };
    let length = usize::try_from(length).ok()?;
    let folder = letters.get(..length).filter(|folder| !folder.is_empty())?;
    Some(OsString::from_wide(folder).into())
}
