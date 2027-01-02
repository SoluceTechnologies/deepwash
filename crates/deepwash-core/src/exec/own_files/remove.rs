use std::fs;
use std::io;
use std::path::Path;

use super::OwnFileError;
use super::boundary::check_is_own_file;
use crate::platform::{Dirs, Kind, OWN_FOLDER_NAME, metadata};

pub(in crate::exec) fn remove_file(dirs: &Dirs, file: &Path) -> Result<(), OwnFileError> {
    check_is_own_file(dirs, file)?;
    match remove_name(file) {
        Err(source) if source.kind() != io::ErrorKind::NotFound => Err(OwnFileError::NotWritable {
            file: file.to_path_buf(),
            source,
        }),
        _ => Ok(()),
    }
}

#[allow(
    clippy::disallowed_methods,
    reason = "removes a file of Deepwash, checked to be in its own folders"
)]
fn remove_name(file: &Path) -> io::Result<()> {
    fs::remove_file(file)
}

pub(in crate::exec) fn remove_empty_folder(dirs: &Dirs, folder: &Path) -> io::Result<()> {
    let is_own = [&dirs.config, &dirs.state, &dirs.cache].contains(&&folder.to_path_buf());
    let holds_own =
        cfg!(windows) && folder.ends_with(OWN_FOLDER_NAME) && dirs.state.parent() == Some(folder);
    if !(is_own || holds_own) || !is_an_empty_folder(folder)? {
        return Ok(());
    }
    remove_folder(folder)
}

fn is_an_empty_folder(folder: &Path) -> io::Result<bool> {
    match metadata(folder) {
        Ok(found) if found.kind == Kind::Dir => Ok(fs::read_dir(folder)?.next().is_none()),
        Ok(_) => Ok(false),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error),
    }
}

#[allow(
    clippy::disallowed_methods,
    reason = "removes a folder of Deepwash, which the system refuses when it holds anything"
)]
fn remove_folder(folder: &Path) -> io::Result<()> {
    fs::remove_dir(folder)
}
