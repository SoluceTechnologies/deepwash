use std::env;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

use super::row::OwnerRow;
use super::system_program::SystemPrograms;
use super::table::list_rows;
use crate::exec::probe::{
    ProbeError, ProgramSurroundings, Question, ask_in, find_program, is_executable,
};
use crate::model::{CancelToken, PassedOn};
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
    pub(super) variables: Vec<PassedOn>,
    pub(super) asks_the_system: bool,
    pub(super) is_closed: bool,
    is_made_up: bool,
}

impl OwnerTools {
    pub fn of_this_computer() -> Self {
        if let Some(root) = find_made_up_system() {
            return Self {
                variables: read_kept_variables(),
                ..Self::in_folder(&root)
            };
        }
        let is_closed = [NO_PROGRAMS, SANDBOX]
            .iter()
            .any(|name| env::var_os(name).is_some());
        Self {
            system_programs: SystemPrograms::of_this_computer(),
            search_path: env::var_os("PATH").unwrap_or_default(),
            is_administrator: is_elevated(),
            refused_rights: None,
            variables: read_kept_variables(),
            asks_the_system: cfg!(windows) && !is_closed,
            is_closed,
            is_made_up: false,
        }
    }

    pub(crate) fn in_folder(root: &Path) -> Self {
        Self {
            system_programs: SystemPrograms::in_folder(root),
            search_path: root.join(PROGRAMS_OF_THE_USER).into(),
            is_administrator: false,
            refused_rights: None,
            variables: Vec::new(),
            asks_the_system: false,
            is_closed: false,
            is_made_up: true,
        }
    }

    pub(crate) fn root(&self) -> &Path {
        &self.system_programs.root
    }

    pub(crate) fn find_made_up_root(&self) -> Option<&Path> {
        self.is_made_up.then(|| self.root())
    }

    pub(crate) fn may_look_at_this_computer(&self) -> bool {
        !self.is_closed && !self.is_made_up
    }

    pub(crate) fn ask_about_upkeep(
        &self,
        question: &Question,
        files: &[&OsStr],
        cancel: &CancelToken,
    ) -> Result<Vec<u8>, ProbeError> {
        let search_path = if self.is_closed {
            OsString::new()
        } else if self.is_made_up {
            self.system_programs.write_search_path()
        } else {
            self.search_path.clone()
        };
        ask_in(&search_path, question, files, cancel)
    }

    pub(crate) fn is_on_a_mac(&self) -> bool {
        self.is_made_up || cfg!(target_os = "macos")
    }

    pub(super) fn find_program(&self, row: &OwnerRow) -> Option<PathBuf> {
        if !row.starts_a_program() {
            return None;
        }
        let must_be_of_the_system = row.needs_administrator || row.is_part_of_the_system;
        self.find_named_program(row.program, must_be_of_the_system)
    }

    pub(in crate::exec) fn find_program_of_the_system(&self, name: &str) -> Option<PathBuf> {
        self.find_named_program(name, true)
    }

    pub(super) fn find_named_program(
        &self,
        name: &str,
        must_be_of_the_system: bool,
    ) -> Option<PathBuf> {
        if self.is_closed {
            return None;
        }
        if must_be_of_the_system {
            return self.system_programs.find(name);
        }
        let file_name = match System::CURRENT {
            System::Windows => format!("{name}.exe"),
            System::Linux | System::MacOs => name.to_string(),
        };
        let here = env::current_dir().ok();
        let surroundings = ProgramSurroundings::new(None, here.as_deref());
        find_program(&file_name, &self.search_path, &surroundings).ok()
    }

    pub(in crate::exec) fn list_everywhere(
        &self,
        file_name: &str,
        places_of_the_system: &[&str],
    ) -> Vec<PathBuf> {
        let folders = env::split_paths(&self.search_path).filter(|folder| folder.is_absolute());
        let places = places_of_the_system.iter().filter(|_| !self.is_closed);
        let places = places.map(|place| self.root().join(place));
        let files = folders.chain(places).map(|folder| folder.join(file_name));
        files.filter(|file| is_executable(file)).collect()
    }

    pub(super) fn is_trusted(&self, program: &Path) -> bool {
        !self.is_administrator
            || (self.system_programs).is_changed_only_by_the_administrator(program)
    }

    pub(super) fn list_passed_on(&self, row: &OwnerRow) -> Vec<PassedOn> {
        let kept = self.variables.iter();
        kept.filter(|variable| row.kept_variables.contains(&variable.name()))
            .cloned()
            .collect()
    }

    pub(super) fn find_sudo(&self) -> Option<PathBuf> {
        if cfg!(windows) {
            return None;
        }
        self.system_programs.find(SUDO_PROGRAM)
    }

    pub(super) fn uses_sudo_for(&self, row: &OwnerRow) -> bool {
        row.needs_administrator && !self.is_administrator && row.system != System::Windows
    }

    pub(super) fn choose_search_path(&self, row: &OwnerRow) -> OsString {
        self.choose_search_path_for(row.needs_administrator)
    }

    pub(super) fn choose_search_path_for(&self, needs_administrator: bool) -> OsString {
        if needs_administrator || (cfg!(windows) && self.is_administrator) {
            return self.system_programs.write_search_path();
        }
        let folders = env::split_paths(&self.search_path)
            .filter(|folder| folder.is_absolute() && self.is_trusted(folder));
        env::join_paths(folders).unwrap_or_default()
    }
}

fn find_made_up_system() -> Option<PathBuf> {
    if !cfg!(debug_assertions) {
        return None;
    }
    env::var_os(MADE_UP_SYSTEM).map(PathBuf::from)
}

fn read_kept_variables() -> Vec<PassedOn> {
    let mut names: Vec<&str> = list_rows()
        .flat_map(|row| row.kept_variables)
        .copied()
        .collect();
    names.sort_unstable();
    names.dedup();
    let names = names.into_iter();
    names
        .filter_map(|name| Some(PassedOn::new(name, env::var_os(name)?)))
        .collect()
}
