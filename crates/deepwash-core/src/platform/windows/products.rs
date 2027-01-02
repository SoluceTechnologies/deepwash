use std::io;

use windows::Win32::System::ApplicationInstallationAndServicing::{
    INSTALLPROPERTY_INSTALLEDPRODUCTNAME, MsiGetProductInfoW,
};
use windows::core::{HSTRING, PWSTR};

const LONGEST_NAME: usize = 1_024;
const DONE: u32 = 0;

pub fn read_product_name(code: &str) -> io::Result<String> {
    let mut name = [0; LONGEST_NAME];
    let mut length = name.len() as u32;
    let answer = unsafe {
        MsiGetProductInfoW(
            &HSTRING::from(code),
            INSTALLPROPERTY_INSTALLEDPRODUCTNAME,
            Some(PWSTR(name.as_mut_ptr())),
            Some(&raw mut length),
        )
    };
    if answer != DONE {
        return Err(io::Error::from_raw_os_error(answer.cast_signed()));
    }
    let name = name.get(..length as usize).unwrap_or_default();
    String::from_utf16(name).map_err(io::Error::other)
}
