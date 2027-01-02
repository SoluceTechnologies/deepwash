use std::fs::File;
use std::io;
use std::os::fd::AsFd;
use std::path::{Path, PathBuf};

use rustix::fs::{CWD, Mode, openat};

use super::handles::FOLDER;
use super::one_by_one::list_one_by_one;
use crate::platform::DirEntryMeta;

const LONGEST_NAME: usize = 255;
const LONGEST_FOLDER_PATH: usize = libc::PATH_MAX as usize - LONGEST_NAME - 2;

pub fn is_too_long_for_one_call(folder: &Path) -> bool {
    folder.as_os_str().len() > LONGEST_FOLDER_PATH
}

pub fn list_folder_in_steps(
    folder: &Path,
    each: &mut dyn FnMut(io::Result<DirEntryMeta>),
) -> io::Result<()> {
    list_one_by_one(open_in_steps(folder)?, each)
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

#[cfg(test)]
mod tests;
