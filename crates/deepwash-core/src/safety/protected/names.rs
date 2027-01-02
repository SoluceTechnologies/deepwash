use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

const ANY_START: char = '*';

pub(super) fn find_protected_name(protected: &[&str], names: &[Vec<u8>]) -> Option<String> {
    names
        .iter()
        .map(|name| String::from_utf8_lossy(name).into_owned())
        .find(|name| is_protected_name(protected, name.as_ref()))
}

pub(super) fn find_protected_child(
    protected: &[&str],
    folder: &Path,
) -> io::Result<Option<PathBuf>> {
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        if is_protected_name(protected, &entry.file_name()) {
            return Ok(Some(entry.path()));
        }
    }
    Ok(None)
}

pub(in crate::safety) fn is_protected_name(protected: &[&str], name: &OsStr) -> bool {
    let name = name.to_string_lossy().to_lowercase();
    protected
        .iter()
        .any(|pattern| match pattern.strip_prefix(ANY_START) {
            Some(ending) => name.ends_with(ending),
            None => name == *pattern,
        })
}
