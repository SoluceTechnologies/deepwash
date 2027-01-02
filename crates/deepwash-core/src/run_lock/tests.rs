use std::fs;

use tempfile::TempDir;

use super::{LockError, lock};
use crate::test_dirs::make_dirs;

#[test]
fn second_lock_fails() {
    let sandbox = TempDir::new().unwrap();
    let dirs = make_dirs(sandbox.path());

    let _first = lock(&dirs).unwrap();

    assert!(matches!(lock(&dirs), Err(LockError::AlreadyRunning)));
}

#[test]
fn a_dropped_lock_can_be_taken_again_and_its_file_stays() {
    let sandbox = TempDir::new().unwrap();
    let dirs = make_dirs(sandbox.path());

    drop(lock(&dirs).unwrap());

    assert!(dirs.state.join("run.lock").exists());
    assert!(lock(&dirs).is_ok());
}

#[test]
fn an_unusable_state_folder_is_reported_with_its_cause() {
    let sandbox = TempDir::new().unwrap();
    let mut dirs = make_dirs(sandbox.path());
    fs::write(sandbox.path().join("file"), "").unwrap();
    dirs.state = sandbox.path().join("file").join("state");

    assert!(matches!(lock(&dirs), Err(LockError::NotLockable { .. })));
}
