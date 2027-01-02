use std::fs;
use std::io;
use std::path::Path;

use crate::platform::DirEntryMeta;
use crate::platform::paths::remove_trailing_separator;
use crate::platform::unix::{describe, is_too_long_for_one_call, list_folder_in_steps};

pub fn read_dir_meta(
    folder: &Path,
    each: &mut dyn FnMut(io::Result<DirEntryMeta>),
) -> io::Result<()> {
    if is_too_long_for_one_call(folder) {
        return list_folder_in_steps(folder, each);
    }
    let folder = remove_trailing_separator(folder);
    if !fs::symlink_metadata(&folder)?.is_dir() {
        return Err(io::ErrorKind::NotADirectory.into());
    }
    for entry in fs::read_dir(folder)? {
        each(entry.and_then(|entry| describe_entry(&entry)));
    }
    Ok(())
}

fn describe_entry(entry: &fs::DirEntry) -> io::Result<DirEntryMeta> {
    #[cfg(test)]
    crate::platform::questions::note_question(&entry.path());
    Ok(DirEntryMeta {
        name: entry.file_name(),
        meta: describe(&entry.metadata()?)?,
    })
}
