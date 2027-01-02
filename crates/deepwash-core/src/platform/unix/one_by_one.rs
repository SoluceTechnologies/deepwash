use std::ffi::OsStr;
use std::fs::File;
use std::io;
use std::os::unix::ffi::OsStrExt;

use rustix::fs::Dir;

use crate::platform::{DirEntryMeta, Meta};

pub fn list_one_by_one(
    folder: File,
    each: &mut dyn FnMut(io::Result<DirEntryMeta>),
) -> io::Result<()> {
    for entry in Dir::new(folder.try_clone()?)? {
        let entry = entry?;
        let name = OsStr::from_bytes(entry.file_name().to_bytes());
        if name != "." && name != ".." {
            each(describe_inside(&folder, name).map(|meta| DirEntryMeta {
                name: name.to_os_string(),
                meta,
            }));
        }
    }
    Ok(())
}

#[cfg(target_os = "linux")]
pub fn describe_inside(folder: &File, name: &OsStr) -> io::Result<Meta> {
    use rustix::fs::{Mode, openat};

    use super::handles::ANY_ENTRY;
    use super::metadata::describe_open_file;

    describe_open_file(&openat(folder, name, ANY_ENTRY, Mode::empty())?.into())
}

#[cfg(target_os = "macos")]
pub fn describe_inside(folder: &File, name: &OsStr) -> io::Result<Meta> {
    use rustix::fs::{AtFlags, statat};

    use super::status::describe_status;

    describe_status(&statat(folder, name, AtFlags::SYMLINK_NOFOLLOW)?)
}
