use std::ffi::OsStr;
use std::fs;
use std::io;

use tempfile::TempDir;

use super::{FileType, OpenItem};

#[test]
fn a_folder_on_another_device_is_never_entered() {
    let sandbox = TempDir::new().unwrap();
    let item = sandbox.path().join("item");
    fs::create_dir_all(item.join("subfolder")).unwrap();
    fs::write(item.join("subfolder/file"), "content").unwrap();
    let mut folders = OpenItem::open(&item, false)
        .unwrap()
        .open_folders()
        .unwrap();
    folders.volume ^= 1;

    let error = folders.enter(OsStr::new("subfolder")).unwrap_err();

    assert_eq!(error.kind(), io::ErrorKind::CrossesDevices);
    let names: Vec<_> = folders.list().unwrap();
    assert_eq!(names.len(), 1);
    assert_eq!(names[0].name, "subfolder");
    assert!(item.join("subfolder/file").exists());
}

#[test]
fn a_filesystem_that_does_not_tell_the_type_of_an_entry_is_asked_again() {
    let sandbox = TempDir::new().unwrap();
    let item = sandbox.path().join("item");
    fs::create_dir_all(item.join("folder")).unwrap();
    fs::write(item.join("file"), "").unwrap();
    std::os::unix::fs::symlink("folder", item.join("link")).unwrap();
    let folders = OpenItem::open(&item, false)
        .unwrap()
        .open_folders()
        .unwrap();
    let is_folder = |name: &str| {
        folders
            .is_folder(OsStr::new(name), FileType::Unknown)
            .unwrap()
    };
    assert!(is_folder("folder"));
    assert!(!is_folder("file"));
    assert!(!is_folder("link"));
}
