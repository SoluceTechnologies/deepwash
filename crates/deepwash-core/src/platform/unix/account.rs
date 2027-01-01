use std::ffi::{CStr, OsString, c_char};
use std::io;
use std::mem::MaybeUninit;
use std::os::unix::ffi::OsStringExt;
use std::path::PathBuf;
use std::ptr;

use rustix::process::geteuid;

const FIRST_BUFFER_BYTES: usize = 1 << 12;
const LARGEST_BUFFER_BYTES: usize = 1 << 20;

const ADMINISTRATOR: libc::uid_t = 0;

type Field = fn(&libc::passwd) -> *mut c_char;

const HOME: Field = |entry| entry.pw_dir;
const SHELL: Field = |entry| entry.pw_shell;
const SHELL_WITHOUT_AN_ENTRY: &str = "/bin/sh";

pub fn read_account_home() -> io::Result<Option<PathBuf>> {
    read_field_of(geteuid().as_raw(), FIRST_BUFFER_BYTES, HOME)
        .map(|home| home.filter(|home| !home.as_os_str().is_empty()))
}

pub fn read_login_shells() -> io::Result<Option<Vec<PathBuf>>> {
    let accounts = list_login_accounts(geteuid().as_raw());
    accounts.into_iter().map(read_shell_of).collect()
}

fn list_login_accounts(own: libc::uid_t) -> [libc::uid_t; 2] {
    [own, ADMINISTRATOR]
}

fn read_shell_of(user: libc::uid_t) -> io::Result<Option<PathBuf>> {
    let shell = read_field_of(user, FIRST_BUFFER_BYTES, SHELL)?;
    let shell = shell.map(|shell| {
        if shell.as_os_str().is_empty() {
            SHELL_WITHOUT_AN_ENTRY.into()
        } else {
            shell
        }
    });
    Ok(shell.filter(|shell| shell.is_absolute()))
}

fn read_field_of(
    user: libc::uid_t,
    first_buffer_bytes: usize,
    field: Field,
) -> io::Result<Option<PathBuf>> {
    let mut buffer_bytes = first_buffer_bytes;
    loop {
        match look_up(user, buffer_bytes, field) {
            Ok(found) => return Ok(found),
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

fn look_up(user: libc::uid_t, buffer_bytes: usize, field: Field) -> Result<Option<PathBuf>, i32> {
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
    let text = field(unsafe { &*found });
    if text.is_null() {
        return Ok(None);
    }
    let text = unsafe { CStr::from_ptr(text) }.to_bytes().to_vec();
    Ok(Some(OsString::from_vec(text).into()))
}

#[cfg(test)]
mod tests;
