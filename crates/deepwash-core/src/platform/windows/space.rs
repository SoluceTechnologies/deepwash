use std::io;
use std::path::Path;

use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
use windows::core::HSTRING;

pub fn free_space(path: &Path) -> io::Result<u64> {
    let folder_with_final_separator = HSTRING::from(path.join("").as_path());
    let mut available_bytes = 0;
    unsafe {
        GetDiskFreeSpaceExW(
            &folder_with_final_separator,
            Some(&raw mut available_bytes),
            None,
            None,
        )
    }?;
    Ok(available_bytes)
}

pub fn total_space(path: &Path) -> io::Result<u64> {
    let folder_with_final_separator = HSTRING::from(path.join("").as_path());
    let mut total_bytes = 0;
    unsafe {
        GetDiskFreeSpaceExW(
            &folder_with_final_separator,
            None,
            Some(&raw mut total_bytes),
            None,
        )
    }?;
    Ok(total_bytes)
}
