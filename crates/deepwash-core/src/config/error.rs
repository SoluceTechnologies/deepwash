use std::io;
use std::path::PathBuf;

use crate::exec::OwnFileError;
use crate::run_lock::LockError;

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error(
        "'{}' cannot be read: {source}. Check that it is a file you can open",
        .file.display()
    )]
    Unreadable { file: PathBuf, source: io::Error },
    #[error("'{}' is not valid TOML. Correct it, then try again.\n{message}", .file.display())]
    InvalidSyntax { file: PathBuf, message: String },
    #[error(
        "'{}' holds '{key}', which is not a setting of Deepwash. {}Correct it or remove it, then try again",
        .file.display(),
        suggest(*.nearest)
    )]
    UnknownKey {
        file: PathBuf,
        key: String,
        nearest: Option<&'static str>,
    },
    #[error("in '{}', '{key}' must be {expected}. Correct it, then try again", .file.display())]
    InvalidValue {
        file: PathBuf,
        key: &'static str,
        expected: &'static str,
    },
    #[error(
        "'{}' in '{key}' of '{}' is not a full path. Write it in full, or start it with '~'",
        .path.display(),
        .file.display()
    )]
    RelativePath {
        file: PathBuf,
        key: &'static str,
        path: PathBuf,
    },
    #[error(
        "'{}' in '{key}' of '{}' contains '..'. Write the folder it stands for",
        .path.display(),
        .file.display()
    )]
    ParentStep {
        file: PathBuf,
        key: &'static str,
        path: PathBuf,
    },
    #[error(
        "'{}' is not valid Unicode, so the settings file cannot hold it. Rename it, or keep a folder above it",
        .path.display()
    )]
    NotUnicode { path: PathBuf },
    #[error(
        "'{}' has a layout that cannot be extended safely, so it was left as it is. Add the path by hand",
        .file.display()
    )]
    UnsafeEdit { file: PathBuf },
    #[error(transparent)]
    NotLocked(#[from] LockError),
    #[error(transparent)]
    NotWritable(#[from] OwnFileError),
}

fn suggest(nearest: Option<&str>) -> String {
    nearest.map_or_else(String::new, |key| format!("Did you mean '{key}'? "))
}
