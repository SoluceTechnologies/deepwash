use std::path::Path;

use super::{read_account_home, read_until_null};

#[test]
fn the_profile_folder_is_a_full_path() {
    assert!(read_account_home().unwrap().unwrap().is_absolute());
}

#[test]
fn text_after_the_end_is_ignored() {
    let text: Vec<u16> = "C:\\Users\\me\0rest".encode_utf16().collect();
    assert_eq!(read_until_null(&text), Path::new(r"C:\Users\me"));
}
