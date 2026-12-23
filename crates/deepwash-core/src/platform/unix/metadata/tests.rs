use std::fs::File;
use std::os::unix::net::UnixListener;
use std::path::Path;

use tempfile::TempDir;

use super::metadata;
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
