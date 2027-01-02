use std::fs;
use std::io;
use std::path::Path;

use super::OwnFileError;
use super::boundary::check_is_own_file;
use crate::platform::Dirs;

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
