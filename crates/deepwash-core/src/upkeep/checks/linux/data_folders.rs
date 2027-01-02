use std::path::PathBuf;

use crate::upkeep::computer::Computer;

pub(super) fn find_user_folder(computer: &Computer, name: &str) -> PathBuf {
    let folder = computer.find_folder("XDG_DATA_HOME", ".local/share");
    folder.join(name)
}

pub(super) fn list_system_folders(computer: &Computer, name: &str) -> [PathBuf; 2] {
    let places = ["usr/share", "usr/local/share"];
    places.map(|place| computer.root.join(place).join(name))
}
