use windows::Win32::Security::{TOKEN_ELEVATION, TokenElevation};

use super::owner::{open_process_token, read_token_information};

pub fn is_root_user() -> bool {
    false
}

pub fn is_elevated_by_sudo() -> bool {
    false
}

pub fn is_elevated() -> bool {
    read_elevation() == Some(true)
}

pub fn has_administrator_rights() -> bool {
    read_elevation() != Some(false)
}

fn read_elevation() -> Option<bool> {
    let token = open_process_token()?;
    let elevation = read_token_information(&token, TokenElevation)?;
    let elevation = unsafe { elevation.as_ptr().cast::<TOKEN_ELEVATION>().read() };
    Some(elevation.TokenIsElevated != 0)
}
