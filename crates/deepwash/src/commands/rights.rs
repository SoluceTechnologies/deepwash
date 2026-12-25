use crate::exit::Failure;

pub fn refuse_sudo(is_elevated_by_sudo: bool) -> Result<(), Failure> {
    if !is_elevated_by_sudo {
        return Ok(());
    }
    Err(Failure::refused(
        "'purge' does not run with sudo, because it cleans the projects of your own account and administrator rights would let it remove the files of others. Run the same command without sudo",
    )
    .say_in_short("not with sudo"))
}

pub fn warn_about_administrator(is_root_user: bool) -> Option<&'static str> {
    is_root_user.then_some(
        "this is the administrator account, so the system does not limit what can be removed. Read the list with care",
    )
}

#[cfg(test)]
mod tests;
