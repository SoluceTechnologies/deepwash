use windows::Win32::Storage::FileSystem::FILE_ID_128;

use super::identify;

fn file_number(identifier: [u8; 16]) -> Option<u128> {
    let identifier = FILE_ID_128 {
        Identifier: identifier,
    };
    Some(identify(1, identifier, 0).ok()?.file)
}

#[test]
fn placeholder_identifiers_are_refused() {
    assert_eq!(file_number([0; 16]), None);
    assert_eq!(file_number([0xFF; 16]), None);
}

#[test]
fn all_the_bytes_of_an_identifier_count() {
    let mut identifier = [0; 16];
    identifier[0] = 1;
    identifier[15] = 1;
    assert_eq!(file_number(identifier), Some(1 | (1 << 120)));
}
