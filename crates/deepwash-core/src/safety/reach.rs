use std::env;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

use super::environment::SANDBOX_VARIABLE;
use super::sandbox::locate_sandbox;
use crate::platform::{normalize_for_comparison, resolve_path};

const MADE_UP_SYSTEM: &str = "DEEPWASH_TEST_SYSTEM";
const ROOT: &str = "/";
const FOLDERS_OF_PROGRAMS: [&str; 5] = ["user-bin", "usr/bin", "usr/sbin", "bin", "sbin"];

#[derive(Debug, Clone)]
pub(crate) struct Reach {
    pub root: PathBuf,
    sandbox: Option<Vec<PathBuf>>,
    has_a_made_up_system: bool,
}

pub(crate) fn find_made_up_system() -> Option<PathBuf> {
    if !cfg!(debug_assertions) {
        return None;
    }
    env::var_os(MADE_UP_SYSTEM).map(PathBuf::from)
}

impl Reach {
    pub fn of_this_run() -> Self {
        Self::choose(
            env::var_os(SANDBOX_VARIABLE).as_deref(),
            find_made_up_system(),
        )
    }

    #[cfg(test)]
    pub fn everywhere_from(root: &Path) -> Self {
        Self {
            root: root.to_path_buf(),
            sandbox: None,
            has_a_made_up_system: false,
        }
    }

    pub(super) fn choose(sandbox: Option<&OsStr>, made_up_system: Option<PathBuf>) -> Self {
        let real = sandbox.map(|sandbox| locate_sandbox(sandbox).ok());
        let has_a_made_up_system = made_up_system.is_some();
        let root = made_up_system.or_else(|| real.clone().flatten());
        let given = sandbox.map(PathBuf::from);
        Self {
            root: root.unwrap_or_else(|| ROOT.into()),
            sandbox: real.map(|real| {
                let spellings = real.and_then(|real| Some([given?, real]));
                let spellings = spellings.into_iter().flatten();
                spellings
                    .map(|folder| normalize_for_comparison(&folder))
                    .collect()
            }),
            has_a_made_up_system,
        }
    }

    pub fn has_a_sandbox(&self) -> bool {
        self.sandbox.is_some()
    }

    pub fn holds(&self, path: &Path) -> bool {
        self.is_any_spelling(|sandbox| normalize_for_comparison(path).starts_with(sandbox))
    }

    pub fn holds_or_leads_to(&self, path: &Path) -> bool {
        let path = normalize_for_comparison(path);
        self.is_any_spelling(|sandbox| path.starts_with(sandbox) || sandbox.starts_with(&path))
    }

    pub fn find_folders_of_programs(&self) -> Option<OsString> {
        if !self.has_a_sandbox() && !self.has_a_made_up_system {
            return None;
        }
        let usual = env::var_os("PATH").unwrap_or_default();
        let folders: Vec<PathBuf> = if self.has_a_made_up_system {
            let folders = FOLDERS_OF_PROGRAMS.iter();
            folders
                .map(|folder| {
                    folder
                        .split('/')
                        .fold(self.root.clone(), |way, name| way.join(name))
                })
                .collect()
        } else {
            env::split_paths(&usual).collect()
        };
        let is_inside = |folder: &PathBuf| resolve_path(folder).is_ok_and(|real| self.holds(&real));
        env::join_paths(folders.into_iter().filter(is_inside)).ok()
    }

    fn is_any_spelling(&self, is_wanted: impl Fn(&Path) -> bool) -> bool {
        let sandbox = self.sandbox.as_ref();
        sandbox.is_none_or(|spellings| spellings.iter().any(|sandbox| is_wanted(sandbox)))
    }
}
