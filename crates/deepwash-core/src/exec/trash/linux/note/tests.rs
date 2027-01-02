use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::time::SystemTime;

use super::write_note;

#[test]
fn a_note_has_its_three_lines_and_every_strange_byte_as_a_number() {
    let path = Path::new(OsStr::from_bytes(
        b"/home/me/50% of \xc3\xa9t\xc3\xa9\n[Trash Info]/a\xff=~",
    ));
    let note = write_note(path, SystemTime::now(), |_| {
        Some("2027-01-02T03:04:05".into())
    });
    let expected = "[Trash Info]\n\
        Path=/home/me/50%25%20of%20%C3%A9t%C3%A9%0A%5BTrash%20Info%5D/a%FF%3D~\n\
        DeletionDate=2027-01-02T03:04:05\n";
    assert_eq!(String::from_utf8(note).unwrap(), expected);
}
