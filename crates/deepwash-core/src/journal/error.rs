use std::io;
use std::path::PathBuf;

use crate::exec::OwnFileError;

#[derive(Debug, thiserror::Error)]
pub enum JournalError {
    #[error(
        "the history file '{}' cannot be written: {source}. Check the permissions of its folder and the free space",
        .file.display()
    )]
    NotWritable { file: PathBuf, source: io::Error },
    #[error(
        "the history file '{}' cannot be read: {source}. Check that you can open it",
        .file.display()
    )]
    Unreadable { file: PathBuf, source: io::Error },
    #[error(
        "the history file '{}' is a link, so it was left alone. Remove the link, then try again",
        .file.display()
    )]
    LinkedFile { file: PathBuf },
    #[error(transparent)]
    NotRotated(#[from] OwnFileError),
}
