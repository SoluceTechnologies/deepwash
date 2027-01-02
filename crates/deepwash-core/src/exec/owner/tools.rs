use std::env;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use super::row::OwnerRow;
use super::system_program::SystemPrograms;
use crate::exec::probe::{ProgramSurroundings, find_program};
use crate::platform::is_elevated;
use crate::safety::System;

const NO_PROGRAMS: &str = "DEEPWASH_NO_OWNER_PROGRAMS";
const SANDBOX: &str = "DEEPWASH_SANDBOX";
const MADE_UP_SYSTEM: &str = "DEEPWASH_TEST_SYSTEM";
pub(super) const PROGRAMS_OF_THE_USER: &str = "user-bin";
pub(super) const SUDO_PROGRAM: &str = "sudo";

#[derive(Debug, Clone)]
pub struct OwnerTools {
    pub(super) system_programs: SystemPrograms,
    pub(super) search_path: OsString,
    pub(super) is_administrator: bool,
    pub(super) refused_rights: Option<String>,
    is_closed: bool,
}

impl OwnerTools {
    pub fn of_this_computer() -> Self {
        if let Some(root) = find_made_up_system() {
            return Self::in_folder(&root);
        }
        let is_closed = [NO_PROGRAMS, SANDBOX]
            .iter()
            .any(|name| env::var_os(name).is_some());
        Self {
            system_programs: SystemPrograms::of_this_computer(),
            search_path: env::var_os("PATH").unwrap_or_default(),
            is_administrator: is_elevated(),
            refused_rights: None,
            is_closed,
        }
    }

    pub(crate) fn in_folder(root: &Path) -> Self {
        Self {
            system_programs: SystemPrograms::in_folder(root),
            search_path: root.join(PROGRAMS_OF_THE_USER).into(),
            is_administrator: false,
            refused_rights: None,
            is_closed: false,
        }
    }

    pub(super) fn root(&self) -> &Path {
        &self.system_programs.root
    }

    pub(super) fn find_program(&self, row: &OwnerRow) -> Option<PathBuf> {
        if self.is_closed {
            return None;
        }
        if row.needs_administrator {
            return self.system_programs.find(row.program);
        }
        let file_name = match System::CURRENT {
            System::Windows => format!("{}.exe", row.program),
            System::Linux | System::MacOs => row.program.to_string(),
        };
        let here = env::current_dir().ok();
        let surroundings = ProgramSurroundings::new(None, here.as_deref());
        find_program(&file_name, &self.search_path, &surroundings)
    }

    pub(super) fn find_sudo(&self) -> Option<PathBuf> {
        if cfg!(windows) {
            return None;
        }
        self.system_programs.find(SUDO_PROGRAM)
    }

    pub(super) fn uses_sudo_for(&self, row: &OwnerRow) -> bool {
        row.needs_administrator && !self.is_administrator
    }

    pub(super) fn choose_search_path(&self, row: &OwnerRow) -> OsString {
        if row.needs_administrator {
            return self.system_programs.write_search_path();
        }
        let folders = env::split_paths(&self.search_path).filter(|folder| folder.is_absolute());
        env::join_paths(folders).unwrap_or_default()
    }
}

fn find_made_up_system() -> Option<PathBuf> {
    if !cfg!(debug_assertions) {
        return None;
    }
    env::var_os(MADE_UP_SYSTEM).map(PathBuf::from)
}
