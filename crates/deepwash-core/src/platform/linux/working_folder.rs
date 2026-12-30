use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};

use rustix::fs::{Mode, OFlags, open, openat};

use crate::model::FileIdentity;
use crate::platform::unix::describe_open_file;

const DEEPEST_FOLDER: usize = 4_096;
const FOLDER_TO_IDENTIFY: OFlags = OFlags::PATH.union(OFlags::DIRECTORY).union(OFlags::CLOEXEC);

pub fn identify_folders_under_other_names(
    process_id: u32,
    shown_folder: Option<&Path>,
) -> Vec<FileIdentity> {
    let link = PathBuf::from(format!("/proc/{process_id}/cwd"));
    if shown_folder.is_some_and(|shown| is_same_folder(shown, &link)) {
        return Vec::new();
    }
    let mut folders = Vec::new();
    let _ = identify_upwards(&link, &mut folders);
    folders
}

fn is_same_folder(one: &Path, other: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;

    let identify = |path| fs::metadata(path).map(|found| (found.dev(), found.ino()));
    identify(one).is_ok_and(|one| identify(other).is_ok_and(|other| one == other))
}

fn identify_upwards(link: &Path, folders: &mut Vec<FileIdentity>) -> io::Result<()> {
    let mut folder: File = open(link, FOLDER_TO_IDENTIFY, Mode::empty())?.into();
    for _ in 0..DEEPEST_FOLDER {
        let identity = describe_open_file(&folder)?.identity;
        if folders.last() == Some(&identity) {
            break;
        }
        folders.push(identity);
        folder = openat(&folder, "..", FOLDER_TO_IDENTIFY, Mode::empty())?.into();
    }
    Ok(())
}
