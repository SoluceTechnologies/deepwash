use std::ffi::OsString;
use std::io;
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;

use windows::Win32::Foundation::ERROR_INSUFFICIENT_BUFFER;
use windows::Win32::UI::Shell::GetUserProfileDirectoryW;
use windows::core::PWSTR;

use super::handle::borrow_handle;
use super::owner::open_process_token;

const FIRST_LENGTH: u32 = 260;

pub fn read_account_home() -> io::Result<Option<PathBuf>> {
    let token = open_process_token().ok_or_else(io::Error::last_os_error)?;
    let mut length = FIRST_LENGTH;
    loop {
        let mut text = vec![0; length as usize];
        let given_length = length;
        let outcome = unsafe {
            GetUserProfileDirectoryW(
                borrow_handle(&token),
                Some(PWSTR(text.as_mut_ptr())),
                &raw mut length,
            )
        };
        match outcome {
            Ok(()) => return Ok(Some(read_until_null(&text))),
            Err(error)
                if error.code() == ERROR_INSUFFICIENT_BUFFER.to_hresult()
                    && length > given_length => {}
            Err(error) => return Err(error.into()),
        }
    }
}

pub fn read_login_shells() -> io::Result<Option<Vec<PathBuf>>> {
    Ok(None)
}

fn read_until_null(text: &[u16]) -> PathBuf {
    let path = text.split(|unit| *unit == 0).next().unwrap_or_default();
    OsString::from_wide(path).into()
}

#[cfg(test)]
mod tests;
