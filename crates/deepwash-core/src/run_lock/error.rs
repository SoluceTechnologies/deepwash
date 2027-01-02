use std::io;
use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
pub enum LockError {
    #[error(
        "another run of Deepwash is removing files, or waits for an answer in another terminal. Finish that one first, then try again"
    )]
    AlreadyRunning,
    #[error(
        "'{}' cannot be locked: {source}. Check the permissions of its folder and the free space",
        .file.display()
    )]
    NotLockable { file: PathBuf, source: io::Error },
}
