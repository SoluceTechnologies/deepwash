use std::ffi::OsStr;
use std::fs::File;
use std::io;
use std::os::fd::AsFd;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use rustix::fs::{CWD, Dir, Mode, openat};

use super::handles::FOLDER;
use crate::platform::{DirEntryMeta, Meta};

const LONGEST_NAME: usize = 255;
const LONGEST_FOLDER_PATH: usize = libc::PATH_MAX as usize - LONGEST_NAME - 2;

pub fn is_too_long_for_one_call(folder: &Path) -> bool {
    folder.as_os_str().len() > LONGEST_FOLDER_PATH
}

pub fn list_folder_in_steps(
    folder: &Path,
    each: &mut dyn FnMut(io::Result<DirEntryMeta>),
) -> io::Result<()> {
    let folder = open_in_steps(folder)?;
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

fn open_in_steps(folder: &Path) -> io::Result<File> {
    let mut reached: Option<File> = None;
    let mut step = PathBuf::new();
    for component in folder.components() {
        if step.as_os_str().len() + component.as_os_str().len() >= LONGEST_FOLDER_PATH {
            reached = Some(open_step(reached.as_ref(), &step)?);
            step.clear();
        }
        step.push(component);
    }
    open_step(reached.as_ref(), &step)
}

fn open_step(reached: Option<&File>, step: &Path) -> io::Result<File> {
    let start = reached.map_or(CWD, File::as_fd);
    Ok(openat(start, step, FOLDER, Mode::empty())?.into())
}

#[cfg(target_os = "linux")]
fn describe_inside(folder: &File, name: &OsStr) -> io::Result<Meta> {
    use super::handles::ANY_ENTRY;
    use super::metadata::describe_open_file;

    describe_open_file(&openat(folder, name, ANY_ENTRY, Mode::empty())?.into())
}

#[cfg(target_os = "macos")]
fn describe_inside(folder: &File, name: &OsStr) -> io::Result<Meta> {
    use rustix::fs::{AtFlags, statat};

    use super::status::describe_status;

    describe_status(&statat(folder, name, AtFlags::SYMLINK_NOFOLLOW)?)
}

#[cfg(test)]
mod tests;
