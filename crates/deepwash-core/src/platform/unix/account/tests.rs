use super::{
    FIRST_BUFFER_BYTES, HOME, SHELL, look_up, means_no_entry, read_account_shell, read_field_of,
};

const ADMINISTRATOR: libc::uid_t = 0;
const NOBODY_HAS_THIS_NUMBER: libc::uid_t = 3_999_999_123;

#[test]
fn the_home_of_the_administrator_is_a_full_path() {
    let home = read_field_of(ADMINISTRATOR, FIRST_BUFFER_BYTES, HOME)
        .unwrap()
        .unwrap();
    assert!(home.is_absolute(), "{}", home.display());
}

#[test]
fn a_user_without_an_entry_has_no_home() {
    assert_eq!(
        read_field_of(NOBODY_HAS_THIS_NUMBER, FIRST_BUFFER_BYTES, HOME).unwrap(),
        None
    );
}

#[test]
fn a_buffer_that_is_too_small_grows() {
    assert_eq!(look_up(ADMINISTRATOR, 1, HOME), Err(libc::ERANGE));
    assert!(read_field_of(ADMINISTRATOR, 1, HOME).unwrap().is_some());
}

#[test]
fn only_the_codes_for_a_missing_entry_mean_no_entry() {
    for code in [libc::ENOENT, libc::ESRCH] {
        assert!(means_no_entry(code), "{code}");
    }
    for code in [
        libc::EACCES,
        libc::EBADF,
        libc::EINTR,
        libc::EIO,
        libc::EMFILE,
        libc::ENFILE,
        libc::ENOMEM,
        libc::EPERM,
        libc::ERANGE,
    ] {
        assert!(!means_no_entry(code), "{code}");
    }
}

#[test]
fn the_shell_comes_from_the_entry_of_the_account() {
    let shell = read_field_of(ADMINISTRATOR, FIRST_BUFFER_BYTES, SHELL).unwrap();
    assert!(shell.unwrap().to_str().unwrap().contains("sh"));
    if let Some(shell) = read_account_shell().unwrap() {
        assert!(shell.is_absolute(), "{}", shell.display());
    }
}
