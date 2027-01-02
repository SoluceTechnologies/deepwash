use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use tempfile::TempDir;

use crate::journal::{History, history};
use crate::model::{
    DockerKind, FileIdentity, InUse, Item, Method, Risk, Size, State, Target, Tool,
};
use crate::platform::Dirs;
use crate::run_lock::{RunLock, lock};
use crate::test_dirs::make_dirs;

pub(super) struct Sandbox {
    folder: TempDir,
    pub dirs: Dirs,
}

impl Sandbox {
    pub(super) fn new() -> Self {
        let folder = TempDir::new().unwrap();
        let dirs = make_dirs(folder.path());
        Self { folder, dirs }
    }

    pub(super) fn path(&self, name: &str) -> PathBuf {
        self.folder.path().join(name)
    }

    pub(super) fn journal_file(&self) -> PathBuf {
        self.dirs.state.join("journal.jsonl")
    }

    pub(super) fn read_journal(&self) -> String {
        fs::read_to_string(self.journal_file()).unwrap()
    }

    pub(super) fn append_raw(&self, text: &str) {
        fs::create_dir_all(&self.dirs.state).unwrap();
        OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.journal_file())
            .unwrap()
            .write_all(text.as_bytes())
            .unwrap();
    }

    pub(super) fn replace_journal_by_a_folder(&self) {
        fs::remove_file(self.journal_file()).unwrap();
        fs::create_dir(self.journal_file()).unwrap();
    }

    #[cfg(unix)]
    pub(super) fn replace_journal_by_a_link(&self, target: &Path) {
        fs::remove_file(self.journal_file()).unwrap();
        std::os::unix::fs::symlink(target, self.journal_file()).unwrap();
    }

    pub(super) fn lock(&self) -> RunLock {
        lock(&self.dirs).unwrap()
    }

    pub(super) fn history(&self) -> History {
        history(&self.dirs).unwrap()
    }
}

pub(super) fn make_item(id: &str, target: Target) -> Item {
    Item {
        id: id.to_string(),
        tool: Tool::Purge,
        group: "rust".to_string(),
        label: format!("label of {id}"),
        details: Vec::new(),
        reasons_not_ticked: Vec::new(),
        target,
        size: Size::Exact(10),
        risk: Risk::Safe,
        preselected: true,
        state: State::Available,
        last_used: None,
        blocked_by: Vec::new(),
        stops_first: Vec::new(),
    }
}

pub(super) fn make_folder_item(id: &str, path: &Path) -> Item {
    make_item(
        id,
        Target::Path {
            path: path.to_path_buf(),
            root: path.to_path_buf(),
            identity: FileIdentity {
                volume: 1,
                file: 2,
                created: None,
            },
            method: Method::Delete,
        },
    )
}

pub(super) fn make_image_item(id: &str) -> Item {
    let mut item = make_item(
        id,
        Target::Docker {
            engine: "local".to_string(),
            engine_identity: None,
            kind: DockerKind::Image,
            id: "sha256:abc".to_string(),
            refs: ["app:latest".to_string()].into(),
            digests: [].into(),
            created: None,
            cache_limit: None,
            consent: None,
            used_elsewhere: InUse::No,
        },
    );
    item.tool = Tool::Docker;
    item
}
