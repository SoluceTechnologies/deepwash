use super::{FIRST_BUFFER_BYTES, look_up_home, read_home_of};

const ADMINISTRATOR: libc::uid_t = 0;
const NOBODY_HAS_THIS_NUMBER: libc::uid_t = 3_999_999_123;

#[test]
fn the_home_of_the_administrator_is_a_full_path() {
    let home = read_home_of(ADMINISTRATOR, FIRST_BUFFER_BYTES)
        .unwrap()
        .unwrap();
    assert!(home.is_absolute(), "{}", home.display());
}

#[test]
fn a_user_without_an_entry_has_no_home() {
    assert_eq!(
        read_home_of(NOBODY_HAS_THIS_NUMBER, FIRST_BUFFER_BYTES).unwrap(),
        None
    );
}

#[test]
fn a_buffer_that_is_too_small_grows() {
    assert_eq!(look_up_home(ADMINISTRATOR, 1), Err(libc::ERANGE));
    assert!(read_home_of(ADMINISTRATOR, 1).unwrap().is_some());
}
