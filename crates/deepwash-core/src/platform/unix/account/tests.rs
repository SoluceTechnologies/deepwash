use super::{
    ADMINISTRATOR, FIRST_BUFFER_BYTES, describe_entry, list_login_accounts, look_up_entry,
    means_no_entry, read_entry_of, read_login_shells, read_shell_of,
};

const NOBODY_HAS_THIS_NUMBER: libc::uid_t = 3_999_999_123;

#[test]
fn the_entry_of_the_administrator_has_a_name_and_a_full_path() {
    let entry = read_entry_of(ADMINISTRATOR, FIRST_BUFFER_BYTES, describe_entry);
    let entry = entry.unwrap().unwrap();
    assert_eq!(entry.name, "root");
    assert!(entry.home.is_absolute(), "{entry:?}");
}

#[test]
fn a_user_without_an_entry_has_no_home() {
    assert_eq!(
        read_entry_of(NOBODY_HAS_THIS_NUMBER, FIRST_BUFFER_BYTES, describe_entry).unwrap(),
        None
    );
}

#[test]
fn a_buffer_that_is_too_small_grows() {
    assert_eq!(
        look_up_entry(ADMINISTRATOR, 1, describe_entry),
        Err(libc::ERANGE)
    );
    let entry = read_entry_of(ADMINISTRATOR, 1, describe_entry).unwrap();
    assert!(entry.is_some());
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
fn the_shells_of_the_account_and_of_the_administrator_are_full_paths() {
    let shell = read_shell_of(ADMINISTRATOR).unwrap().unwrap();
    assert!(shell.to_str().unwrap().contains("sh"));
    assert_eq!(list_login_accounts(1_000), [1_000, ADMINISTRATOR]);
    assert_eq!(read_shell_of(NOBODY_HAS_THIS_NUMBER).unwrap(), None);
    if let Some(shells) = read_login_shells().unwrap() {
        assert!(shells.contains(&shell));
        assert!(shells.iter().all(|shell| shell.is_absolute()));
    }
}
