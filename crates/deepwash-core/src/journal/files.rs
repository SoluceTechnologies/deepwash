use std::fs;
use std::path::{Path, PathBuf};

use super::JournalError;

use crate::exec::number_file;
use crate::platform::Dirs;

const JOURNAL_FILE_NAME: &str = "journal.jsonl";

pub(super) const KEPT_FILE_COUNT: usize = 5;
pub(super) const MAXIMUM_FILE_BYTES: u64 = 10_000_000;

pub(super) fn locate_current_file(dirs: &Dirs) -> PathBuf {
    dirs.state.join(JOURNAL_FILE_NAME)
}

pub(super) fn list_older_files(current: &Path) -> impl Iterator<Item = PathBuf> {
    (1..KEPT_FILE_COUNT)
        .rev()
        .map(|number| number_file(current, number))
}

pub(super) fn refuse_link(file: &Path) -> Result<(), JournalError> {
    if is_link(file) {
        return Err(JournalError::LinkedFile {
            file: file.to_path_buf(),
        });
    }
    Ok(())
}

pub(super) fn is_link(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|metadata| metadata.is_symlink())
}
