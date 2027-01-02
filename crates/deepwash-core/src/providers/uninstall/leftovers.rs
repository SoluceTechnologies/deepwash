use std::path::{Path, PathBuf};

use super::Search;
use super::places::tell_when_it_goes;
use crate::applications::{Application, Identifier, Installed};
use crate::platform::Dirs;
use crate::safety::System;
use crate::sanitize::clean_text;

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
    pub caution: Option<&'static str>,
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
    pub goes: WhenItGoes,
    pub(super) must_stay: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Leftovers {
    pub found: Vec<Leftover>,
    pub left_alone: Vec<LeftAlone>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Remnant {
    pub path: PathBuf,
    pub identifier: Identifier,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Remnants {
    pub shown: Vec<Remnant>,
    pub left_alone: Vec<LeftAlone>,
}

pub fn find_leftovers(application: &Application, installed: &Installed, dirs: &Dirs) -> Leftovers {
    match Search::new(installed, dirs) {
        Ok(search) => search.find_left_by(application),
        Err(problem) => {
            let goes = tell_when_it_goes(System::CURRENT, application);
            Leftovers {
                left_alone: vec![problem.of_a_place_not_seen(goes)],
                ..Leftovers::default()
            }
        }
    }
}

impl Leftovers {
    pub fn find_what_forbids_the_removal(
        &self,
        find_refusal: impl Fn(&Path) -> Option<String>,
    ) -> Option<String> {
        let found = self.found.iter().filter(|found| found.goes.is_certain());
        let kept = found.filter_map(|found| Some((&found.path, find_refusal(&found.path)?)));
        let left_alone = self
            .left_alone
            .iter()
            .filter(|place| place.goes.is_certain());
        let staying = left_alone.filter_map(|place| {
            let why = place.must_stay.then(|| place.why.clone());
            Some((&place.path, why.or_else(|| find_refusal(&place.path))?))
        });
        let (path, why) = staying.chain(kept).next()?;
        let shown = clean_text(path.as_os_str());
        Some(format!(
            "its own uninstaller also deletes '{shown}', which must stay: {why}"
        ))
    }
}

impl WhenItGoes {
    pub fn is_certain(self) -> bool {
        self != Self::OnlyWhenChosen
    }
}

impl LeftAlone {
    pub(super) fn new(path: &Path, why: impl Into<String>) -> Self {
        Self {
            path: path.to_path_buf(),
            why: why.into(),
            goes: WhenItGoes::OnlyWhenChosen,
            must_stay: false,
        }
    }

    pub(super) fn of_a_place_not_seen(self, goes: WhenItGoes) -> Self {
        Self {
            goes,
            must_stay: goes.is_certain(),
            ..self
        }
    }
}
