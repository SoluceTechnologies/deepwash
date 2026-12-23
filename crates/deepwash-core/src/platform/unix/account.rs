use std::ffi::{CStr, OsString, c_char};
use std::io;
use std::mem::MaybeUninit;
use std::os::unix::ffi::OsStringExt;
use std::path::PathBuf;
use std::ptr;

use rustix::process::geteuid;

const FIRST_BUFFER_BYTES: usize = 1 << 12;
const LARGEST_BUFFER_BYTES: usize = 1 << 20;

pub fn read_account_home() -> io::Result<Option<PathBuf>> {
    read_home_of(geteuid().as_raw(), FIRST_BUFFER_BYTES)
}

fn read_home_of(user: libc::uid_t, first_buffer_bytes: usize) -> io::Result<Option<PathBuf>> {
    let mut buffer_bytes = first_buffer_bytes;
    loop {
        match look_up_home(user, buffer_bytes) {
            Ok(home) => return Ok(home),
            Err(libc::EINTR) => {}
            Err(libc::ERANGE) if buffer_bytes < LARGEST_BUFFER_BYTES => buffer_bytes *= 2,
            Err(code) if means_no_entry(code) => return Ok(None),
            Err(code) => return Err(io::Error::from_raw_os_error(code)),
        }
    }
}

fn means_no_entry(code: i32) -> bool {
    matches!(code, libc::ENOENT | libc::ESRCH)
}

fn look_up_home(user: libc::uid_t, buffer_bytes: usize) -> Result<Option<PathBuf>, i32> {
    let mut buffer: Vec<c_char> = vec![0; buffer_bytes];
    let mut entry = MaybeUninit::<libc::passwd>::uninit();
    let mut found = ptr::null_mut();
    let status = unsafe {
        libc::getpwuid_r(
            user,
            entry.as_mut_ptr(),
            buffer.as_mut_ptr(),
            buffer.len(),
            &raw mut found,
        )
    };
    if status != 0 {
        return Err(status);
    }
    if found.is_null() {
        return Ok(None);
    }
    let home = unsafe { (*found).pw_dir };
    if home.is_null() {
        return Ok(None);
    }
    let home = unsafe { CStr::from_ptr(home) }.to_bytes().to_vec();
    Ok((!home.is_empty()).then(|| OsString::from_vec(home).into()))
}

#[cfg(test)]
mod tests;
