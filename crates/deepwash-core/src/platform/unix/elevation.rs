use std::env;
use std::ffi::OsStr;
use std::io;

use rustix::process::geteuid;

const ADMINISTRATOR: u32 = 0;

pub fn is_root_user() -> bool {
    geteuid().as_raw() == ADMINISTRATOR
}

pub(crate) fn find_account_number() -> Option<u32> {
    Some(geteuid().as_raw())
}

pub fn is_elevated() -> bool {
    is_root_user()
}

pub fn read_elevation() -> io::Result<bool> {
    Ok(is_root_user())
}

pub fn is_elevated_by_sudo() -> bool {
    is_sudo_session(geteuid().as_raw(), env::var_os("SUDO_UID").as_deref())
}

pub fn has_administrator_rights() -> bool {
    is_root_user()
}

fn is_sudo_session(effective_user: u32, calling_user: Option<&OsStr>) -> bool {
    effective_user == ADMINISTRATOR && calling_user.is_some()
}

#[cfg(test)]
mod tests;
