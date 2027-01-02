use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;

use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{
    FOLDERID_Desktop, FOLDERID_Downloads, KF_FLAG_DONT_VERIFY, SHGetKnownFolderPath,
};
use windows::core::GUID;

use super::account::read_account_home;
use super::paths::{normalize_for_comparison, resolve_path};
use crate::platform::Dirs;

pub fn locate_download_folders(dirs: &Dirs) -> Vec<PathBuf> {
    let is_of_the_account = is_the_home_of_the_account(dirs);
    let choose = |(known, usual): (GUID, &str)| {
        let told = is_of_the_account.then(|| ask_for_folder(&known)).flatten();
        told.unwrap_or_else(|| dirs.home.join(usual))
    };
    let wanted = [
        (FOLDERID_Downloads, "Downloads"),
        (FOLDERID_Desktop, "Desktop"),
    ];
    wanted.map(choose).into()
}

fn is_the_home_of_the_account(dirs: &Dirs) -> bool {
    let home = read_account_home().ok().flatten();
    let home = home.and_then(|home| resolve_path(&home).ok());
    home.is_some_and(|home| normalize_for_comparison(&home) == normalize_for_comparison(&dirs.home))
}

fn ask_for_folder(known: &GUID) -> Option<PathBuf> {
    let text = unsafe { SHGetKnownFolderPath(known, KF_FLAG_DONT_VERIFY, None) }.ok()?;
    let folder = PathBuf::from(OsString::from_wide(unsafe { text.as_wide() }));
    unsafe { CoTaskMemFree(Some(text.as_ptr().cast())) };
    folder.is_absolute().then_some(folder)
}
