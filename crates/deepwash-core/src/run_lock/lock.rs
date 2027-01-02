use std::path::PathBuf;

use super::LockError;
use super::file_lock::{FileLock, try_to_lock};
use crate::platform::Dirs;

const LOCK_FILE_NAME: &str = "run.lock";

#[derive(Debug)]
#[must_use = "the lock is released as soon as it is dropped"]
pub struct RunLock {
    _held: FileLock,
}

pub(crate) fn locate_lock(dirs: &Dirs) -> PathBuf {
    dirs.state.join(LOCK_FILE_NAME)
}

pub fn lock(dirs: &Dirs) -> Result<RunLock, LockError> {
    try_to_lock(dirs, LOCK_FILE_NAME).map(|held| RunLock { _held: held })
}
