use std::path::PathBuf;

use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{
    FOLDERID_ProgramFiles, FOLDERID_ProgramFilesX86, KF_FLAG_DEFAULT, SHGetKnownFolderPath,
};
use windows::core::GUID;

pub fn find_program_folders() -> Vec<PathBuf> {
    let folders = [FOLDERID_ProgramFiles, FOLDERID_ProgramFilesX86];
    folders.iter().filter_map(find_folder).collect()
}

fn find_folder(wanted: &GUID) -> Option<PathBuf> {
    let text = unsafe { SHGetKnownFolderPath(wanted, KF_FLAG_DEFAULT, None) }.ok()?;
    let folder = unsafe { text.to_string() };
    unsafe { CoTaskMemFree(Some(text.0.cast())) };
    folder.ok().map(PathBuf::from)
}
