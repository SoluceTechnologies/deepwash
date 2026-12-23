use std::ffi::OsStr;

use super::is_sudo_session;

#[test]
fn only_an_administrator_coming_from_sudo_is_elevated() {
    let calling_user = Some(OsStr::new("1000"));
    assert!(is_sudo_session(0, calling_user));
    assert!(!is_sudo_session(0, None));
    assert!(!is_sudo_session(1000, calling_user));
    assert!(!is_sudo_session(1000, None));
}
