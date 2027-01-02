use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;

use super::list_names;

fn list_first(name: &[u8]) -> Vec<Vec<u8>> {
    let names = list_names(OsStr::from_bytes(name)).take(3);
    names.map(|name| name.as_bytes().to_vec()).collect()
}

#[test]
fn the_name_comes_first_then_numbers() {
    assert_eq!(
        list_first(b"letter.txt"),
        [&b"letter.txt"[..], b"letter.txt.2", b"letter.txt.3"]
    );
    assert_eq!(list_first(b"a\xff")[1], b"a\xff.2");
    assert_eq!(list_names(OsStr::new("a")).count(), 10_000);
}

#[test]
fn a_long_name_leaves_room_for_its_number_and_the_end_of_its_note() {
    for name in ["x".repeat(255), "é".repeat(127), "€".repeat(85)] {
        for shortened in list_names(OsStr::new(&name)).take(12) {
            assert!(shortened.len() + ".trashinfo".len() <= 255);
            let text = shortened.to_str().unwrap();
            assert!(name.starts_with(text.split('.').next().unwrap()));
        }
    }
    let unreadable = vec![0x80; 255];
    assert_eq!(list_first(&unreadable)[0].len(), 245);
}
