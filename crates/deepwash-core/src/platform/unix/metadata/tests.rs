use std::fs::{self, File};
use std::os::unix::fs::symlink;
use std::os::unix::net::UnixListener;
use std::path::Path;
use std::time::{Duration, UNIX_EPOCH};

use tempfile::TempDir;

use super::{keep_recorded_creation, metadata};
use crate::platform::Kind;

#[test]
fn sparse_file_reports_allocated_bytes() {
    let sandbox = TempDir::new().unwrap();
    let path = sandbox.path().join("sparse");
    File::create(&path).unwrap().set_len(1_000_000_000).unwrap();
    let described = metadata(&path).unwrap();
    assert_eq!(described.len, 1_000_000_000);
    assert!(described.allocated.unwrap() < 1_000_000);
}

#[test]
fn parent_reached_through_a_link_is_the_parent_of_its_target() {
    let sandbox = TempDir::new().unwrap();
    let parent = sandbox.path().join("parent");
    fs::create_dir_all(parent.join("folder")).unwrap();
    let link = sandbox.path().join("link");
    symlink(parent.join("folder"), &link).unwrap();
    let expected = metadata(&parent).unwrap();
    assert_eq!(metadata(&link.join("..")).unwrap(), expected);
    assert_eq!(metadata(&link.join("../")).unwrap(), expected);
}

#[test]
fn creation_time_left_at_zero_is_unknown() {
    let one_second = Duration::from_secs(1);
    assert_eq!(keep_recorded_creation(UNIX_EPOCH), None);
    assert_eq!(keep_recorded_creation(UNIX_EPOCH - one_second), None);
    assert_eq!(
        keep_recorded_creation(UNIX_EPOCH + one_second),
        Some(UNIX_EPOCH + one_second)
    );
}

#[test]
fn socket_is_neither_file_nor_folder() {
    let sandbox = TempDir::new().unwrap();
    let path = sandbox.path().join("socket");
    let _listener = UnixListener::bind(&path).unwrap();
    assert_eq!(metadata(&path).unwrap().kind, Kind::Other);
}

#[test]
fn system_root_belongs_to_the_administrator_only() {
    let is_administrator = rustix::process::geteuid().is_root();
    let described = metadata(Path::new("/")).unwrap();
    assert_eq!(described.owner_is_me, Some(is_administrator));
}
