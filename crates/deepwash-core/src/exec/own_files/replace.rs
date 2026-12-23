use std::fs::{self, OpenOptions, Permissions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process;

use super::OwnFileError;
use super::boundary::check_is_own_file;
use crate::platform::Dirs;

pub(crate) fn replace_file(dirs: &Dirs, file: &Path, contents: &[u8]) -> Result<(), OwnFileError> {
    check_is_own_file(dirs, file)?;
    replace_behind_link(file, contents).map_err(|source| OwnFileError::NotWritable {
        file: file.to_path_buf(),
        source,
    })
}

fn replace_behind_link(file: &Path, contents: &[u8]) -> io::Result<()> {
    let target = follow_link(file)?;
    let permissions = read_permissions(&target)?;
    if permissions.as_ref().is_some_and(Permissions::readonly) {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "the file is read-only",
        ));
    }
    if let Some(folder) = target.parent() {
        fs::create_dir_all(folder)?;
    }
    let temporary = name_temporary_file(&target);
    let written = write_new_file(&temporary, contents, permissions)
        .and_then(|()| move_over(&temporary, &target));
    if written.is_err() {
        discard(&temporary);
    }
    written
}

fn follow_link(file: &Path) -> io::Result<PathBuf> {
    match fs::symlink_metadata(file) {
        Ok(metadata) if metadata.is_symlink() => fs::canonicalize(file),
        Ok(_) => Ok(file.to_path_buf()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(file.to_path_buf()),
        Err(error) => Err(error),
    }
}

fn read_permissions(file: &Path) -> io::Result<Option<Permissions>> {
    match fs::metadata(file) {
        Ok(metadata) => Ok(Some(metadata.permissions())),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

fn name_temporary_file(target: &Path) -> PathBuf {
    let mut name = target.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".{}.tmp", process::id()));
    target.with_file_name(name)
}

fn write_new_file(
    file: &Path,
    contents: &[u8],
    permissions: Option<Permissions>,
) -> io::Result<()> {
    let mut new_file = OpenOptions::new().write(true).create_new(true).open(file)?;
    if let Some(permissions) = permissions {
        new_file.set_permissions(permissions)?;
    }
    new_file.write_all(contents)?;
    new_file.sync_all()
}

#[allow(
    clippy::disallowed_methods,
    reason = "replaces a file of Deepwash, checked to be in its own folders"
)]
fn move_over(temporary: &Path, target: &Path) -> io::Result<()> {
    fs::rename(temporary, target)
}

#[allow(
    clippy::disallowed_methods,
    reason = "removes a temporary file of this module, left by a failed replacement"
)]
fn discard(temporary: &Path) {
    let _ = fs::remove_file(temporary);
}
