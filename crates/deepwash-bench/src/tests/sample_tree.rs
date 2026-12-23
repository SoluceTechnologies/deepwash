use std::collections::BTreeMap;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use tempfile::TempDir;

use crate::{TreeSpec, Truth, generate};

pub struct SampleTree {
    folder: TempDir,
    pub truth: Truth,
}

impl SampleTree {
    pub fn generate(files: u64, seed: u64) -> Self {
        let folder = TempDir::new().unwrap();
        let truth = generate(folder.path(), &TreeSpec { files, seed }).unwrap();
        SampleTree { folder, truth }
    }

    pub fn root(&self) -> &Path {
        self.folder.path()
    }

    pub fn list_entries(&self) -> Entries {
        let mut entries = Entries::new();
        collect_entries(self.root(), self.root(), &mut entries);
        entries
    }
}

impl Drop for SampleTree {
    fn drop(&mut self) {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let locked_folder = self.root().join(crate::layout::UNREADABLE_FOLDER);
            let _ = fs::set_permissions(locked_folder, fs::Permissions::from_mode(0o755));
        }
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
