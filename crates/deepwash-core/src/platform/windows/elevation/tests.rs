use super::{is_elevated, read_elevation};

#[test]
fn the_rights_of_this_program_can_be_read() {
    assert_eq!(read_elevation().unwrap(), is_elevated());
}
