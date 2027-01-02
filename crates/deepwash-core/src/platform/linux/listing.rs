use std::ffi::OsStr;
use std::fs;
use std::io;
use std::os::fd::OwnedFd;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

use rustix::fs::{AtFlags, CWD, Dir, Mode, openat};

use super::status::describe_at;
use crate::platform::DirEntryMeta;
use crate::platform::paths::remove_trailing_separator;
use crate::platform::unix::{FOLDER, is_too_long_for_one_call, list_folder_in_steps};

pub fn read_dir_meta(
    folder: &Path,
    each: &mut dyn FnMut(io::Result<DirEntryMeta>),
) -> io::Result<()> {
    if is_too_long_for_one_call(folder) {
        return list_folder_in_steps(folder, each);
    }
    let folder = remove_trailing_separator(folder);
    let opened = openat(CWD, &*folder, FOLDER, Mode::empty())?;
    for entry in Dir::new(opened.try_clone()?)? {
        let entry = entry?;
        let name = OsStr::from_bytes(entry.file_name().to_bytes());
        if name != "." && name != ".." {
            each(describe_entry(&opened, &folder, name));
        }
    }
    Ok(())
}

fn describe_entry(opened: &OwnedFd, folder: &Path, name: &OsStr) -> io::Result<DirEntryMeta> {
    #[cfg(test)]
    crate::platform::questions::note_question(&folder.join(name));
    Ok(DirEntryMeta {
        name: name.to_os_string(),
        meta: describe_at(opened, name, AtFlags::SYMLINK_NOFOLLOW, || {
            fs::symlink_metadata(folder.join(name))
        })?,
    })
}
