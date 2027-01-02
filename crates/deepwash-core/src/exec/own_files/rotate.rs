use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::OwnFileError;
use super::boundary::check_is_own_file;
use crate::platform::Dirs;

pub(crate) fn number_file(file: &Path, number: usize) -> PathBuf {
    match file.extension() {
        Some(extension) => {
            let mut numbered_extension = std::ffi::OsString::from(format!("{number}."));
            numbered_extension.push(extension);
            file.with_extension(numbered_extension)
        }
        None => file.with_extension(number.to_string()),
    }
}

pub(crate) fn rotate_files(
    dirs: &Dirs,
    file: &Path,
    kept_count: usize,
) -> Result<(), OwnFileError> {
    check_is_own_file(dirs, file)?;
    for number in (1..kept_count).rev() {
        let newer = match number {
            1 => file.to_path_buf(),
            _ => number_file(file, number - 1),
        };
        move_if_present(&newer, &number_file(file, number)).map_err(|source| {
            OwnFileError::NotWritable {
                file: newer,
                source,
            }
        })?;
    }
    Ok(())
}

#[allow(
    clippy::disallowed_methods,
    reason = "rotates files of Deepwash, checked to be in its own folders"
)]
fn move_if_present(source: &Path, destination: &Path) -> io::Result<()> {
    match fs::rename(source, destination) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        result => result,
    }
}
