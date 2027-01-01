use windows::Win32::Security::{TOKEN_ELEVATION, TokenElevation};

use super::owner::{open_process_token, read_token_information};

pub fn is_root_user() -> bool {
    false
}

pub fn is_elevated_by_sudo() -> bool {
    false
}

pub fn has_administrator_rights() -> bool {
    let token = open_process_token();
    let elevation = token.and_then(|token| read_token_information(&token, TokenElevation));
    elevation.is_none_or(|elevation| {
        let elevation = unsafe { elevation.as_ptr().cast::<TOKEN_ELEVATION>().read() };
        elevation.TokenIsElevated != 0
    })
}
