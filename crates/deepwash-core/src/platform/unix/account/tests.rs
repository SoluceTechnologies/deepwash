use super::{look_up_home, read_home_of};

const ADMINISTRATOR: libc::uid_t = 0;
const NOBODY_HAS_THIS_NUMBER: libc::uid_t = 3_999_999_123;

#[test]
fn the_home_of_the_administrator_is_a_full_path() {
    let home = read_home_of(ADMINISTRATOR).unwrap().unwrap();
    assert!(home.is_absolute(), "{}", home.display());
}

#[test]
fn a_user_without_an_entry_has_no_home() {
    assert_eq!(read_home_of(NOBODY_HAS_THIS_NUMBER).unwrap(), None);
}

#[test]
fn a_buffer_that_is_too_small_is_reported() {
    assert_eq!(look_up_home(ADMINISTRATOR, 1), Err(libc::ERANGE));
}
