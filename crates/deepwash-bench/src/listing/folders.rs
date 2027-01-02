use std::ffi::OsString;
use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

pub struct ListedFolder {
    pub path: PathBuf,
    #[cfg_attr(
        not(target_os = "macos"),
        allow(dead_code, reason = "only the system call pass of macOS reads them")
    )]
    pub subfolder_names: Vec<OsString>,
}

pub struct FolderSet {
    pub folders: Vec<ListedFolder>,
    pub entries: u64,
}

pub fn collect_folders(root: &Path) -> io::Result<FolderSet> {
    let mut set = FolderSet {
        folders: Vec::new(),
        entries: 0,
    };
    let mut waiting = vec![root.to_path_buf()];
    while let Some(path) = waiting.pop() {
        let listing = match fs::read_dir(&path) {
            Ok(listing) => listing,
            Err(error) if error.kind() == ErrorKind::PermissionDenied => continue,
            Err(error) => return Err(error),
        };
        let mut subfolder_names = Vec::new();
        for entry in listing {
            let entry = entry?;
            set.entries += 1;
            if entry.file_type()?.is_dir() {
                waiting.push(entry.path());
                subfolder_names.push(entry.file_name());
            }
        }
        set.folders.push(ListedFolder {
            path,
            subfolder_names,
        });
    }
    Ok(set)
}
