use std::env;
use std::path::{Path, PathBuf};

use super::search::Search;
use crate::applications::{Application, Installed};
use crate::platform::{Dirs, Mounts};
use crate::safety::System;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LeftoverKind {
    Cache,
    Settings,
    Data,
    Agent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tie {
    Identifier,
    NameInInformation,
    Program,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Leftover {
    pub path: PathBuf,
    pub kind: LeftoverKind,
    pub tie: Tie,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeftAlone {
    pub path: PathBuf,
    pub why: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Leftovers {
    pub found: Vec<Leftover>,
    pub left_alone: Vec<LeftAlone>,
}

pub fn find_leftovers(application: &Application, installed: &Installed, dirs: &Dirs) -> Leftovers {
    let mounts = match Mounts::load() {
        Ok(mounts) => mounts,
        Err(error) => {
            let why = format!("the list of mounted disks cannot be read: {error}");
            let mut nothing = Leftovers::default();
            nothing.leave_alone(LeftAlone::new(&dirs.home, why));
            return nothing;
        }
    };
    let search = Search {
        system: System::CURRENT,
        dirs,
        mounts: &mounts,
        find_variable: &|name| env::var_os(name),
    };
    search.find(application, installed)
}

impl Leftovers {
    pub(super) fn add(&mut self, leftover: Leftover) {
        if !self.found.iter().any(|known| known.path == leftover.path) {
            self.found.push(leftover);
        }
    }

    pub(super) fn leave_alone(&mut self, place: LeftAlone) {
        let is_offered = self.found.iter().any(|known| known.path == place.path);
        let is_known = |known: &LeftAlone| known.path == place.path;
        if !is_offered && !self.left_alone.iter().any(is_known) {
            self.left_alone.push(place);
        }
    }
}

impl LeftAlone {
    pub(super) fn new(path: &Path, why: impl Into<String>) -> Self {
        Self {
            path: path.to_path_buf(),
            why: why.into(),
        }
    }
}
