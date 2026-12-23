use std::path::{Path, PathBuf};

use super::find::{is_executable, resolve};

const STUB: &str = "/usr/bin/git";
const GIT_IN_DEVELOPER_FOLDER: &str = "usr/bin/git";
#[cfg(target_os = "macos")]
const DEVELOPER_FOLDERS: [&str; 3] = [
    "/var/db/xcode_select_link",
    "/Library/Developer/CommandLineTools",
    "/Applications/Xcode.app/Contents/Developer",
];

#[cfg(target_os = "macos")]
pub fn avoid_stub(program: PathBuf) -> Option<PathBuf> {
    replace_stub(program, &DEVELOPER_FOLDERS.map(PathBuf::from))
}

pub fn replace_stub(program: PathBuf, developer_folders: &[PathBuf]) -> Option<PathBuf> {
    if resolve(&program) != Path::new(STUB) {
        return Some(program);
    }
    developer_folders
        .iter()
        .map(|folder| folder.join(GIT_IN_DEVELOPER_FOLDER))
        .find(|git| is_executable(git))
}
