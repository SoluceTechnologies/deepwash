use std::ffi::OsString;
use std::os::unix::ffi::OsStringExt;
use std::path::PathBuf;

pub fn find_program_file(process_id: u32) -> Option<PathBuf> {
    let process_id = libc::c_int::try_from(process_id).ok()?;
    let mut path = vec![0_u8; usize::try_from(libc::PROC_PIDPATHINFO_MAXSIZE).ok()?];
    let capacity = u32::try_from(path.len()).ok()?;
    let length = unsafe { libc::proc_pidpath(process_id, path.as_mut_ptr().cast(), capacity) };
    let length = usize::try_from(length).ok().filter(|length| *length > 0)?;
    path.truncate(length);
    Some(OsString::from_vec(path).into())
}
