use std::fs::{self, File, OpenOptions, TryLockError};
use std::io;
use std::path::Path;

use super::LockError;
use crate::platform::Dirs;

const LOCK_FILE_NAME: &str = "run.lock";

#[derive(Debug)]
pub struct RunLock {
    file: File,
}

impl Drop for RunLock {
    fn drop(&mut self) {
        let _ = self.file.unlock();
    }
}

pub fn lock(dirs: &Dirs) -> Result<RunLock, LockError> {
    let path = dirs.state.join(LOCK_FILE_NAME);
    let fail = |source| LockError::NotLockable {
        file: path.clone(),
        source,
    };
    let file = open_lock_file(&dirs.state, &path).map_err(fail)?;
    match file.try_lock() {
        Ok(()) => Ok(RunLock { file }),
        Err(TryLockError::WouldBlock) => Err(LockError::AlreadyRunning),
        Err(TryLockError::Error(source)) => Err(fail(source)),
    }
}

fn open_lock_file(folder: &Path, path: &Path) -> io::Result<File> {
    fs::create_dir_all(folder)?;
    OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)
}
