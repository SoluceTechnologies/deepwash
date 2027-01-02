use deepwash_core::platform::{is_elevated_by_sudo, is_root_user};

use crate::exit::Failure;

pub fn refuse_sudo(
    command: &str,
    what_it_cleans: &str,
    is_elevated_by_sudo: bool,
) -> Result<(), Failure> {
    if !is_elevated_by_sudo {
        return Ok(());
    }
    Err(Failure::refused(format!(
        "'{command}' does not run with sudo, because it cleans the {what_it_cleans} of your own account and administrator rights would let it remove the files of others. Run the same command without sudo"
    ))
    .say_in_short("not with sudo"))
}

pub fn warn_about_administrator(is_root_user: bool) -> Option<&'static str> {
    is_root_user.then_some(
        "this is the administrator account, so the system does not limit what can be removed. Read the list with care",
    )
}

pub fn warn_about_a_root_login() -> Option<&'static str> {
    warn_about_administrator(is_root_user() && !is_elevated_by_sudo())
}

#[cfg(test)]
mod tests;
