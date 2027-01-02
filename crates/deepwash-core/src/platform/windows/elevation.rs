use std::io;

use windows::Win32::Security::{GetTokenInformation, TOKEN_ELEVATION, TokenElevation};

use super::handle::borrow_handle;
use super::owner::open_process_token;

pub fn is_root_user() -> bool {
    false
}

pub fn is_elevated_by_sudo() -> bool {
    false
}

pub(crate) fn find_account_number() -> Option<u32> {
    None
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

pub fn has_administrator_rights() -> bool {
    read_elevation().unwrap_or(true)
}

#[cfg(test)]
mod tests;
