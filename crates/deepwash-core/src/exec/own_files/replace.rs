use std::fs::{self, File, OpenOptions, Permissions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process;
use std::sync::atomic::{AtomicU64, Ordering};

use super::OwnFileError;
use super::boundary::check_is_own_file;
use crate::platform::{Dirs, restrict_file_to_owner, restrict_folder_to_owner};

pub(crate) fn replace_file(dirs: &Dirs, file: &Path, contents: &[u8]) -> Result<(), OwnFileError> {
    check_is_own_file(dirs, file)?;
    replace_behind_link(file, contents).map_err(|source| report_unwritable(file, source))
}

pub(crate) fn replace_private_file(
    dirs: &Dirs,
    file: &Path,
    contents: &[u8],
) -> Result<(), OwnFileError> {
    check_is_own_file(dirs, file)?;
    replace_link_itself(file, contents).map_err(|source| report_unwritable(file, source))
}

fn report_unwritable(file: &Path, source: io::Error) -> OwnFileError {
    OwnFileError::NotWritable {
        file: file.to_path_buf(),
        source,
    }
}

fn replace_link_itself(file: &Path, contents: &[u8]) -> io::Result<()> {
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
        if !fs::symlink_metadata(folder)?.is_symlink() {
            restrict_folder_to_owner(folder)?;
        }
    }
    write_then_move(&name_temporary_file(file), file, |mut new_file| {
        restrict_file_to_owner(&new_file)?;
        new_file.write_all(contents)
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
    write_then_move(&name_temporary_file(&target), &target, |new_file| {
        fill_file(new_file, contents, permissions)
    })
}

pub(super) fn write_then_move(
    temporary: &Path,
    target: &Path,
    fill: impl FnOnce(File) -> io::Result<()>,
) -> io::Result<()> {
    let new_file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(temporary)?;
    let written = fill(new_file).and_then(|()| move_over(temporary, target));
    if written.is_err() {
        discard(temporary);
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
    static NAMED_COUNT: AtomicU64 = AtomicU64::new(0);
    let sequence = NAMED_COUNT.fetch_add(1, Ordering::Relaxed);
    let mut name = target.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".{}.{sequence}.tmp", process::id()));
    target.with_file_name(name)
}

fn fill_file(mut file: File, contents: &[u8], permissions: Option<Permissions>) -> io::Result<()> {
    if let Some(permissions) = permissions {
        file.set_permissions(permissions)?;
    }
    file.write_all(contents)?;
    file.sync_all()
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
    reason = "removes the temporary file that the failed call just created"
)]
fn discard(temporary: &Path) {
    let _ = fs::remove_file(temporary);
}
