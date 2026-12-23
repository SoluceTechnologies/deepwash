use std::fs::{self, File, OpenOptions, TryLockError};
use std::io;
use std::path::{Path, PathBuf};

use super::LockError;
use crate::platform::Dirs;

#[derive(Debug)]
pub(crate) struct FileLock {
    file: File,
}

impl Drop for FileLock {
    fn drop(&mut self) {
        let _ = self.file.unlock();
    }
}

pub(super) fn try_to_lock(dirs: &Dirs, name: &str) -> Result<FileLock, LockError> {
    let (file, path) = open_lock_file(dirs, name)?;
    match file.try_lock() {
        Ok(()) => Ok(FileLock { file }),
        Err(TryLockError::WouldBlock) => Err(LockError::AlreadyRunning),
        Err(TryLockError::Error(source)) => Err(LockError::NotLockable { file: path, source }),
    }
}

pub(crate) fn wait_for_lock(dirs: &Dirs, name: &str) -> Result<FileLock, LockError> {
    let (file, path) = open_lock_file(dirs, name)?;
    match file.lock() {
        Ok(()) => Ok(FileLock { file }),
        Err(source) => Err(LockError::NotLockable { file: path, source }),
    }
}

fn open_lock_file(dirs: &Dirs, name: &str) -> Result<(File, PathBuf), LockError> {
    let path = dirs.state.join(name);
    match create_and_open(&dirs.state, &path) {
        Ok(file) => Ok((file, path)),
        Err(source) => Err(LockError::NotLockable { file: path, source }),
    }
}

fn create_and_open(folder: &Path, path: &Path) -> io::Result<File> {
    fs::create_dir_all(folder)?;
    OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)
}
