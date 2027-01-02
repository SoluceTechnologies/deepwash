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

const ADMINISTRATOR: libc::uid_t = 0;
const SHELL_WITHOUT_AN_ENTRY: &str = "/bin/sh";

type Reader<T> = fn(&libc::passwd) -> Option<T>;

pub fn read_account_home() -> io::Result<Option<PathBuf>> {
    Ok(read_account_entry()?.map(|entry| entry.home))
}

pub fn read_account_entry() -> io::Result<Option<AccountEntry>> {
    read_entry_of(geteuid().as_raw(), FIRST_BUFFER_BYTES, describe_entry)
}

pub fn read_login_shells() -> io::Result<Option<Vec<PathBuf>>> {
    let accounts = list_login_accounts(geteuid().as_raw());
    accounts.into_iter().map(read_shell_of).collect()
}

fn list_login_accounts(own: libc::uid_t) -> [libc::uid_t; 2] {
    [own, ADMINISTRATOR]
}

fn read_shell_of(user: libc::uid_t) -> io::Result<Option<PathBuf>> {
    let shell = read_entry_of(user, FIRST_BUFFER_BYTES, find_shell)?;
    Ok(shell.filter(|shell| shell.is_absolute()))
}

fn describe_entry(entry: &libc::passwd) -> Option<AccountEntry> {
    let name = read_text(entry.pw_name)?;
    let home = PathBuf::from(read_text(entry.pw_dir)?);
    (!home.as_os_str().is_empty()).then_some(AccountEntry { name, home })
}

fn find_shell(entry: &libc::passwd) -> Option<PathBuf> {
    let shell = read_text(entry.pw_shell)?;
    Some(if shell.is_empty() {
        SHELL_WITHOUT_AN_ENTRY.into()
    } else {
        shell.into()
    })
}

fn read_text(text: *const c_char) -> Option<OsString> {
    if text.is_null() {
        return None;
    }
    let text = unsafe { CStr::from_ptr(text) };
    Some(OsString::from_vec(text.to_bytes().to_vec()))
}

fn read_entry_of<T>(
    user: libc::uid_t,
    first_buffer_bytes: usize,
    read: Reader<T>,
) -> io::Result<Option<T>> {
    let mut buffer_bytes = first_buffer_bytes;
    loop {
        match look_up_entry(user, buffer_bytes, read) {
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

fn look_up_entry<T>(
    user: libc::uid_t,
    buffer_bytes: usize,
    read: Reader<T>,
) -> Result<Option<T>, i32> {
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
    Ok(read(unsafe { &*found }))
}

#[cfg(test)]
mod tests;
