use std::ffi::OsString;
use std::fs::{self, Permissions};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use crate::exec::removal::race::{Step, interfere};
use crate::exec::trash::{Trash, TrashError};
use crate::model::Method;
use crate::safety::Cleared;
use crate::safety::tests::fixtures::{TemporaryHome, with_method};

pub const FOLDERS: [&str; 3] = ["", "files", "info"];
pub const FILE: &str = "Downloads/old/setup.pkg";

pub struct Scene {
    pub home: TemporaryHome,
    pub file: PathBuf,
    pub place: PathBuf,
}

impl Scene {
    pub fn new() -> Self {
        let home = TemporaryHome::new();
        Self {
            file: home.create_file(FILE),
            place: home.path(".local/share/Trash"),
            home,
        }
    }

    pub fn make_trash(&self) {
        for folder in FOLDERS {
            let folder = self.place.join(folder);
            fs::create_dir_all(&folder).unwrap();
            fs::set_permissions(&folder, Permissions::from_mode(0o700)).unwrap();
        }
    }

    pub fn clear(&self, path: &Path) -> Cleared {
        let item = with_method(self.home.describe(path), Method::Trash);
        self.home.open_gate().check(&item).unwrap()
    }

    pub fn take(&self, path: &Path) -> Result<PathBuf, TrashError> {
        Trash::at(&self.place).take(&self.clear(path))
    }

    pub fn take_with_interference(
        &self,
        wanted: Step,
        change: impl FnOnce() + 'static,
    ) -> Result<PathBuf, TrashError> {
        let cleared = self.clear(&self.file);
        let mut change = Some(change);
        let (outcome, reached) = interfere(
            move |step| {
                if step == wanted
                    && let Some(change) = change.take()
                {
                    change();
                }
            },
            || Trash::at(&self.place).take(&cleared),
        );
        assert!(reached.contains(&wanted), "{wanted:?} was never reached");
        outcome
    }

    pub fn list(&self, folder: &str) -> Vec<OsString> {
        let Ok(entries) = fs::read_dir(self.place.join(folder)) else {
            return Vec::new();
        };
        let mut names: Vec<OsString> = entries.map(|entry| entry.unwrap().file_name()).collect();
        names.sort_unstable();
        names
    }

    pub fn read_note(&self, name: &str) -> String {
        let note = self.place.join("info").join(format!("{name}.trashinfo"));
        fs::read_to_string(note).unwrap()
    }

    pub fn assert_nothing_went(&self) {
        assert_eq!(fs::read_to_string(&self.file).unwrap(), "content");
        assert!(self.list("files").is_empty());
        assert!(self.list("info").is_empty(), "{:?}", self.list("info"));
    }
}
