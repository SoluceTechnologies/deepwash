use std::ffi::{CStr, OsString, c_char};
use std::io;
use std::mem::MaybeUninit;
use std::os::unix::ffi::OsStringExt;
use std::path::PathBuf;
use std::ptr;

use rustix::process::geteuid;

use crate::platform::AccountEntry;

const FIRST_BUFFER_BYTES: usize = 1 << 12;
const LARGEST_BUFFER_BYTES: usize = 1 << 20;

pub fn read_account_home() -> io::Result<Option<PathBuf>> {
    Ok(read_account_entry()?.map(|entry| entry.home))
}

pub fn read_account_entry() -> io::Result<Option<AccountEntry>> {
    read_entry_of(geteuid().as_raw(), FIRST_BUFFER_BYTES)
}

fn read_entry_of(user: libc::uid_t, first_buffer_bytes: usize) -> io::Result<Option<AccountEntry>> {
    let mut buffer_bytes = first_buffer_bytes;
    loop {
        match look_up_entry(user, buffer_bytes) {
            Ok(entry) => return Ok(entry),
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

fn look_up_entry(user: libc::uid_t, buffer_bytes: usize) -> Result<Option<AccountEntry>, i32> {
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
    let (name, home) = unsafe { ((*found).pw_name, (*found).pw_dir) };
    if name.is_null() || home.is_null() {
        return Ok(None);
    }
    let read = |text| OsString::from_vec(unsafe { CStr::from_ptr(text) }.to_bytes().to_vec());
    let home = PathBuf::from(read(home));
    let name = read(name);
    Ok((!home.as_os_str().is_empty()).then_some(AccountEntry { name, home }))
}

#[cfg(test)]
mod tests;
