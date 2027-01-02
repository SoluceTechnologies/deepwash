use std::fs;
use std::io;
use std::path::{Path, PathBuf};

const ENDINGS: [&str; 9] = [
    "app",
    "appex",
    "bundle",
    "dext",
    "framework",
    "plugin",
    "prefPane",
    "systemextension",
    "xpc",
];

pub(super) fn has_ending(path: &Path, endings: &[&str]) -> bool {
    let ending = path.extension().and_then(|found| found.to_str());
    ending.is_some_and(|found| {
        endings
            .iter()
            .any(|known| found.eq_ignore_ascii_case(known))
    })
}

pub(super) fn list_bundles_inside(bundle: &Path) -> io::Result<Vec<PathBuf>> {
    let is_a_bundle = |entry: &Entry| entry.is_folder && has_ending(&entry.path, &ENDINGS);
    list_inside(bundle, is_a_bundle)
}

pub(super) struct Entry {
    pub path: PathBuf,
    pub is_folder: bool,
    pub is_link: bool,
}

pub(super) fn list_inside(
    folder: &Path,
    is_wanted: impl Fn(&Entry) -> bool,
) -> io::Result<Vec<PathBuf>> {
    let mut wanted = Vec::new();
    let mut folders = vec![folder.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder)? {
            let entry = entry?;
            let kind = entry.file_type()?;
            let entry = Entry {
                path: entry.path(),
                is_folder: kind.is_dir(),
                is_link: kind.is_symlink(),
            };
            if is_wanted(&entry) {
                wanted.push(entry.path.clone());
            }
            if entry.is_folder {
                folders.push(entry.path);
            }
        }
    }
    wanted.sort();
    Ok(wanted)
}
