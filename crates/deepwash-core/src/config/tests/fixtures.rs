use std::fs;
use std::path::{Path, PathBuf};

use tempfile::TempDir;

use crate::platform::Dirs;

pub(super) struct Sandbox {
    folder: TempDir,
    pub dirs: Dirs,
}

impl Sandbox {
    pub(super) fn new() -> Self {
        let folder = TempDir::new().unwrap();
        let dirs = Dirs {
            home: folder.path().join("home"),
            config: folder.path().join("config"),
            state: folder.path().join("state"),
            cache: folder.path().join("cache"),
        };
        Self { folder, dirs }
    }

    pub(super) fn config_file(&self) -> PathBuf {
        self.dirs.config.join("config.toml")
    }

    pub(super) fn write_config(&self, text: &str) {
        fs::create_dir_all(&self.dirs.config).unwrap();
        fs::write(self.config_file(), text).unwrap();
    }

    pub(super) fn read_config(&self) -> String {
        fs::read_to_string(self.config_file()).unwrap()
    }

    pub(super) fn path(&self, name: &str) -> PathBuf {
        self.folder.path().join(name)
    }
}

pub(super) fn quote(path: &Path) -> String {
    format!("'{}'", path.to_str().unwrap())
}
