use super::{refuse_sudo, warn_about_administrator};
use crate::exit::Exit;

#[test]
fn sudo_is_refused_for_purge() {
    let failure = refuse_sudo(true).unwrap_err();
    assert_eq!(failure.exit, Exit::Refused);
    assert!(failure.message.contains("without sudo"));
    assert_eq!(refuse_sudo(false), Ok(()));
}

#[test]
fn a_real_administrator_account_is_allowed_with_a_warning() {
    assert!(warn_about_administrator(true).is_some());
    assert!(warn_about_administrator(false).is_none());
}
