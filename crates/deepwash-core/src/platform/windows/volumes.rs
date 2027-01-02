use std::ffi::OsString;
use std::io;
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;

use windows::Win32::Foundation::{ERROR_MORE_DATA, ERROR_NO_MORE_FILES, HANDLE, MAX_PATH};
use windows::Win32::Storage::FileSystem::{
    FindFirstVolumeW, FindNextVolumeW, FindVolumeClose, GetVolumePathNamesForVolumeNameW,
};
use windows::core::PCWSTR;

pub type VolumeName = [u16; MAX_PATH as usize];

struct VolumeSearch(HANDLE);

impl Drop for VolumeSearch {
    fn drop(&mut self) {
        let _ = unsafe { FindVolumeClose(self.0) };
    }
}

pub fn list_volumes() -> io::Result<Vec<VolumeName>> {
    let mut name: VolumeName = [0; MAX_PATH as usize];
    let search = VolumeSearch(unsafe { FindFirstVolumeW(&mut name) }?);
    let mut volumes = vec![name];
    loop {
        match unsafe { FindNextVolumeW(search.0, &mut name) } {
            Ok(()) => volumes.push(name),
            Err(error) if error.code() == ERROR_NO_MORE_FILES.to_hresult() => return Ok(volumes),
            Err(error) => return Err(error.into()),
        }
    }
}

pub fn list_mount_folders(volume: &VolumeName) -> io::Result<Vec<PathBuf>> {
    let mut names = vec![0; MAX_PATH as usize];
    loop {
        let mut required_length = 0;
        let outcome = unsafe {
            GetVolumePathNamesForVolumeNameW(
                PCWSTR(volume.as_ptr()),
                Some(&mut names),
                &raw mut required_length,
            )
        };
        match outcome {
            Ok(()) => return Ok(split_names(&names)),
            Err(error) if error.code() == ERROR_MORE_DATA.to_hresult() => {
                names.resize(names.len() * 2, 0);
            }
            Err(error) => return Err(error.into()),
        }
    }
}

fn split_names(names: &[u16]) -> Vec<PathBuf> {
    names
        .split(|character| *character == 0)
        .take_while(|name| !name.is_empty())
        .map(|name| OsString::from_wide(name).into())
        .collect()
}
