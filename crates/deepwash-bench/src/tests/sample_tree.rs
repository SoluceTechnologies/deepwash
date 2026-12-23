use std::collections::BTreeMap;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::TemporaryTree;

pub type SampleTree = TemporaryTree;

impl SampleTree {
    pub fn list_entries(&self) -> Entries {
        let mut entries = Entries::new();
        collect_entries(self.root(), self.root(), &mut entries);
        entries
    }
}

pub type Entries = BTreeMap<PathBuf, (fs::FileType, SystemTime)>;

pub fn collect_entries(folder: &Path, root: &Path, entries: &mut Entries) {
    let listing = match fs::read_dir(folder) {
        Err(error) if error.kind() == ErrorKind::PermissionDenied => return,
        listing => listing.unwrap(),
    };
    for entry in listing {
        let path = entry.unwrap().path();
        let metadata = fs::symlink_metadata(&path).unwrap();
        let relative_path = path.strip_prefix(root).unwrap().to_path_buf();
        entries.insert(
            relative_path,
            (metadata.file_type(), metadata.modified().unwrap()),
        );
        if metadata.is_dir() {
            collect_entries(&path, root, entries);
        }
    }
}
