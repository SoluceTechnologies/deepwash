use std::fs::{self, File, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};

use super::JournalError;

use crate::exec::number_file;
use crate::platform::{Dirs, restrict_file_to_owner, restrict_folder_to_owner};

const JOURNAL_FILE_NAME: &str = "journal.jsonl";

pub(super) const KEPT_FILE_COUNT: usize = 5;
pub(super) const MAXIMUM_FILE_BYTES: u64 = 10_000_000;

pub(super) fn locate_current_file(dirs: &Dirs) -> PathBuf {
    dirs.state.join(JOURNAL_FILE_NAME)
}

pub(crate) fn list_journal_files(dirs: &Dirs) -> Vec<PathBuf> {
    let current = locate_current_file(dirs);
    list_older_files(&current)
        .chain([current.clone()])
        .collect()
}

pub(super) fn list_older_files(current: &Path) -> impl Iterator<Item = PathBuf> {
    (1..KEPT_FILE_COUNT)
        .rev()
        .map(|number| number_file(current, number))
}

pub(super) fn prepare_files(folder: &Path, current: &Path) -> Result<(), JournalError> {
    for file in list_older_files(current).chain([current.to_path_buf()]) {
        refuse_link(&file)?;
    }
    prepare_folder(folder).map_err(|source| report_unwritable(folder, source))?;
    for older in list_older_files(current) {
        restrict_if_present(&older).map_err(|source| report_unwritable(&older, source))?;
    }
    open_private_file(current).map(drop)
}

pub(super) fn open_private_file(file: &Path) -> Result<File, JournalError> {
    refuse_link(file)?;
    create_and_restrict(file).map_err(|source| report_unwritable(file, source))
}

pub(super) fn refuse_link(file: &Path) -> Result<(), JournalError> {
    if is_link(file) {
        return Err(JournalError::LinkedFile {
            file: file.to_path_buf(),
        });
    }
    Ok(())
}

pub(super) fn report_unwritable(file: &Path, source: io::Error) -> JournalError {
    JournalError::NotWritable {
        file: file.to_path_buf(),
        source,
    }
}

fn is_link(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|metadata| metadata.is_symlink())
}

fn prepare_folder(folder: &Path) -> io::Result<()> {
    fs::create_dir_all(folder)?;
    if is_link(folder) {
        return Ok(());
    }
    restrict_folder_to_owner(folder)
}

fn restrict_if_present(file: &Path) -> io::Result<()> {
    match File::open(file) {
        Ok(opened) => restrict_file_to_owner(&opened),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

fn create_and_restrict(path: &Path) -> io::Result<File> {
    let file = OpenOptions::new()
        .read(true)
        .append(true)
        .create(true)
        .open(path)?;
    restrict_file_to_owner(&file)?;
    Ok(file)
}
