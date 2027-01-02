use std::ffi::OsString;
use std::io;
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;

use windows::Win32::Security::{GetTokenInformation, TOKEN_ELEVATION, TokenElevation};
use windows::Win32::System::SystemInformation::GetSystemWindowsDirectoryW;

use super::handle::borrow_handle;
use super::owner::open_process_token;

const LONGEST_FOLDER: usize = 1_024;

pub fn is_root_user() -> bool {
    false
}

pub fn is_elevated_by_sudo() -> bool {
    false
}

pub fn is_elevated() -> bool {
    read_elevation().unwrap_or(false)
}

pub fn read_elevation() -> io::Result<bool> {
    let token = open_process_token().ok_or_else(io::Error::last_os_error)?;
    let mut elevation = TOKEN_ELEVATION::default();
    let mut written_bytes = 0;
    unsafe {
        GetTokenInformation(
            borrow_handle(&token),
            TokenElevation,
            Some((&raw mut elevation).cast()),
            size_of::<TOKEN_ELEVATION>() as u32,
            &raw mut written_bytes,
        )
    }?;
    Ok(elevation.TokenIsElevated != 0)
}

pub fn find_system_folder() -> Option<PathBuf> {
    let mut letters = [0; LONGEST_FOLDER];
    let length = unsafe { GetSystemWindowsDirectoryW(Some(&mut letters)) };
    let length = usize::try_from(length).ok()?;
    let folder = letters.get(..length).filter(|folder| !folder.is_empty())?;
    Some(OsString::from_wide(folder).into())
}

#[cfg(test)]
mod tests;
