use std::ffi::{CString, c_char, c_int, c_void};
use std::fs::Metadata;
use std::io;
use std::os::macos::fs::MetadataExt;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::ptr;

const EXTENDED_LIST: c_int = 0x100;
const FIRST_ENTRY: c_int = 0;
const NEXT_ENTRY: c_int = -1;
const DENIES: c_int = 2;
const RESTRICTED: u32 = 0x0008_0000;
const NOT_UNLINKED: u32 = 0x0010_0000;
const NOT_REMOVED_BY_ROOT: u32 = libc::UF_IMMUTABLE
    | libc::SF_IMMUTABLE
    | libc::UF_APPEND
    | libc::SF_APPEND
    | RESTRICTED
    | NOT_UNLINKED;

unsafe extern "C" {
    fn acl_get_link_np(path: *const c_char, kind: c_int) -> *mut c_void;
    fn acl_get_entry(list: *mut c_void, which: c_int, entry: *mut *mut c_void) -> c_int;
    fn acl_get_tag_type(entry: *mut c_void, tag: *mut c_int) -> c_int;
    fn acl_free(list: *mut c_void) -> c_int;
}

struct AccessList(*mut c_void);

impl Drop for AccessList {
    fn drop(&mut self) {
        unsafe { acl_free(self.0) };
    }
}

pub fn gives_rights_beyond_its_mode(path: &Path) -> io::Result<bool> {
    let path = CString::new(path.as_os_str().as_bytes())?;
    let list = unsafe { acl_get_link_np(path.as_ptr(), EXTENDED_LIST) };
    if list.is_null() {
        let error = io::Error::last_os_error();
        return match error.raw_os_error() {
            Some(libc::ENOENT) => Ok(false),
            _ => Err(error),
        };
    }
    Ok(holds_more_than_refusals(&AccessList(list)))
}

fn holds_more_than_refusals(list: &AccessList) -> bool {
    let mut which = FIRST_ENTRY;
    loop {
        let mut entry = ptr::null_mut();
        if unsafe { acl_get_entry(list.0, which, &raw mut entry) } != 0 {
            return false;
        }
        let mut tag = 0;
        if unsafe { acl_get_tag_type(entry, &raw mut tag) } != 0 || tag != DENIES {
            return true;
        }
        which = NEXT_ENTRY;
    }
}

pub fn is_held_by_the_system(found: &Metadata) -> bool {
    found.st_flags() & NOT_REMOVED_BY_ROOT != 0
}

#[cfg(test)]
#[allow(
    clippy::disallowed_methods,
    reason = "tests change the access lists of their own temporary files"
)]
mod tests;
