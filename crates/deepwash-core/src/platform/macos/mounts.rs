use std::ffi::{OsString, c_char, c_int};
use std::io;
use std::os::unix::ffi::OsStringExt;
use std::ptr;

use crate::platform::mounts::Mount;

const SPARE_ENTRIES: usize = 8;
const AUTOMOUNT: &[u8] = b"autofs";
const LOCAL_FILESYSTEM_FLAG: u32 = libc::MNT_LOCAL as u32;

pub fn read_mounts() -> io::Result<Vec<Mount>> {
    Ok(list_all_filesystems()?.iter().map(describe_mount).collect())
}

pub(super) fn list_all_filesystems() -> io::Result<Vec<libc::statfs>> {
    let mut capacity = count_filesystems()? + SPARE_ENTRIES;
    loop {
        let filesystems = list_filesystems(capacity)?;
        if filesystems.len() < capacity {
            return Ok(filesystems);
        }
        capacity *= 2;
    }
}

fn count_filesystems() -> io::Result<usize> {
    let count = unsafe { libc::getfsstat(ptr::null_mut(), 0, libc::MNT_NOWAIT) };
    usize::try_from(count).map_err(|_| io::Error::last_os_error())
}

fn list_filesystems(capacity: usize) -> io::Result<Vec<libc::statfs>> {
    let mut filesystems = Vec::<libc::statfs>::with_capacity(capacity);
    let buffer_bytes =
        c_int::try_from(capacity * size_of::<libc::statfs>()).map_err(io::Error::other)?;
    let count =
        unsafe { libc::getfsstat(filesystems.as_mut_ptr(), buffer_bytes, libc::MNT_NOWAIT) };
    let count = usize::try_from(count).map_err(|_| io::Error::last_os_error())?;
    unsafe { filesystems.set_len(count.min(capacity)) };
    Ok(filesystems)
}

pub(super) fn describe_mount(filesystem: &libc::statfs) -> Mount {
    let is_local = filesystem.f_flags & LOCAL_FILESYSTEM_FLAG != 0;
    let kind = read_text(&filesystem.f_fstypename);
    Mount {
        path: OsString::from_vec(read_text(&filesystem.f_mntonname)).into(),
        is_known_as_remote: is_remote_filesystem(&kind, is_local),
        is_automount: kind == AUTOMOUNT,
        shown: None,
    }
}

pub fn read_text(field: &[c_char]) -> Vec<u8> {
    field
        .iter()
        .take_while(|character| **character != 0)
        .map(|character| character.cast_unsigned())
        .collect()
}

fn is_remote_filesystem(name: &[u8], is_local: bool) -> bool {
    let runs_in_user_space = name.windows(b"fuse".len()).any(|part| part == b"fuse");
    !is_local || runs_in_user_space || name == AUTOMOUNT
}

#[cfg(test)]
mod tests;
