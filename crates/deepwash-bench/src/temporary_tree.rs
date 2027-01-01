use std::io;
use std::path::{Path, PathBuf};

use tempfile::TempDir;

use crate::layout::UNREADABLE_FOLDER;
use crate::platform::make_readable;
use crate::{TreeSpec, Truth, generate};

pub struct TemporaryTree {
    pub truth: Truth,
    locked_folder: UnlockedOnDrop,
    folder: TempDir,
}

struct UnlockedOnDrop(PathBuf);

impl Drop for UnlockedOnDrop {
    fn drop(&mut self) {
        let _missing_when_generation_stopped_early = make_readable(&self.0);
    }
}

impl TemporaryTree {
    pub fn generate(files: u64, seed: u64) -> io::Result<Self> {
        let folder = TempDir::new()?;
        let locked_folder = UnlockedOnDrop(folder.path().join(UNREADABLE_FOLDER));
        let spec = TreeSpec {
            files,
            seed,
            small_files: 0,
        };
        let truth = generate(folder.path(), &spec)?;
        Ok(Self {
            truth,
            locked_folder,
            folder,
        })
    }

    pub fn root(&self) -> &Path {
        self.folder.path()
    }

    pub fn remove(self) -> io::Result<()> {
        drop(self.locked_folder);
        self.folder.close()
    }
}
