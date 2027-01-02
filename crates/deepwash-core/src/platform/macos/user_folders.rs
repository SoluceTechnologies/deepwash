use std::path::PathBuf;

use crate::platform::Dirs;

pub fn locate_download_folders(dirs: &Dirs) -> Vec<PathBuf> {
    ["Downloads", "Desktop"]
        .map(|name| dirs.home.join(name))
        .into()
}
