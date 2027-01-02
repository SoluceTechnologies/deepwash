use std::fs::{self, File, OpenOptions};
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

use tempfile::TempDir;
use windows::Win32::Storage::FileSystem::{
    DELETE, FILE_FLAG_BACKUP_SEMANTICS, FILE_READ_ATTRIBUTES,
};

use super::delete_when_closed;
use crate::exec::removal::windows::SHARED;

fn open_to_delete(path: &Path) -> File {
    OpenOptions::new()
        .access_mode((DELETE | FILE_READ_ATTRIBUTES).0)
        .share_mode(SHARED.0)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0)
        .open(path)
        .unwrap()
}

fn make_read_only(path: &Path) {
    let mut permissions = fs::metadata(path).unwrap().permissions();
    permissions.set_readonly(true);
    fs::set_permissions(path, permissions).unwrap();
}

fn is_read_only(path: &Path) -> bool {
    fs::metadata(path).unwrap().permissions().readonly()
}

fn create_read_only_file(sandbox: &TempDir) -> PathBuf {
    let file = sandbox.path().join("file");
    fs::write(&file, "content").unwrap();
    make_read_only(&file);
    file
}

#[test]
fn a_read_only_file_with_one_name_goes_without_the_newer_deletion() {
    let sandbox = TempDir::new().unwrap();
    let file = create_read_only_file(&sandbox);
    delete_when_closed(&open_to_delete(&file)).unwrap();
    assert!(!file.exists());
}

#[test]
fn a_read_only_file_with_two_names_keeps_both_and_its_attribute() {
    let sandbox = TempDir::new().unwrap();
    let file = create_read_only_file(&sandbox);
    let other = sandbox.path().join("other");
    fs::hard_link(&file, &other).unwrap();
    let error = delete_when_closed(&open_to_delete(&file)).unwrap_err();
    assert!(error.to_string().contains("other names"), "{error}");
    assert!(is_read_only(&file));
    assert!(is_read_only(&other));
}

#[test]
fn a_read_only_folder_that_cannot_be_deleted_stays_read_only() {
    let sandbox = TempDir::new().unwrap();
    let folder = sandbox.path().join("folder");
    fs::create_dir(&folder).unwrap();
    fs::write(folder.join("file"), "content").unwrap();
    make_read_only(&folder);
    assert!(delete_when_closed(&open_to_delete(&folder)).is_err());
    assert!(is_read_only(&folder));
    assert!(folder.join("file").exists());
}
