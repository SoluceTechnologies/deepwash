use std::path::{Path, PathBuf};

use super::Search;
use crate::applications::{Application, Installed, SourceProblem};
use crate::platform::Dirs;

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
    Program,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WhenItGoes {
    OnlyWhenChosen,
    WithTheApplication,
    WithTheApplicationButASnapshotStays { days: u32 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Leftover {
    pub path: PathBuf,
    pub kind: LeftoverKind,
    pub tie: Tie,
    pub goes: WhenItGoes,
    pub agent: Option<ShownAgent>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShownAgent {
    pub label: String,
    pub program: PathBuf,
    pub bears_the_identifier: bool,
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

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SearchedElsewhere {
    pub found: Vec<Application>,
    pub unreadable: Vec<SourceProblem>,
}

pub fn find_leftovers(
    application: &Application,
    installed: &Installed,
    elsewhere: Option<&SearchedElsewhere>,
    dirs: &Dirs,
) -> Leftovers {
    match Search::new(installed, elsewhere, dirs) {
        Ok(search) => search.find_left_by(application),
        Err(problem) => Leftovers {
            left_alone: vec![problem],
            ..Leftovers::default()
        },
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
