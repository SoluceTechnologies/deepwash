use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::platform::VariableLookup;
use crate::rules::{Component, MovedBy, PathPattern, Start};
use crate::safety::System;

const FOLDERS_MOVED_ON_LINUX: [(&str, &[&str]); 4] = [
    ("XDG_CACHE_HOME", &[".cache"]),
    ("XDG_CONFIG_HOME", &[".config"]),
    ("XDG_DATA_HOME", &[".local", "share"]),
    ("XDG_STATE_HOME", &[".local", "state"]),
];
const LOCAL_DATA: (&str, &str) = ("LOCALAPPDATA", "AppData/Local");
const ROAMING_DATA: (&str, &str) = ("APPDATA", "AppData/Roaming");

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    Name(OsString),
    AnyName,
}

pub struct Spot {
    pub folder: PathBuf,
    pub steps: Vec<Step>,
    pub moved_to: Option<MovedTo>,
}

pub struct MovedTo {
    pub variable: String,
    pub folder: PathBuf,
}

pub struct Starts<'a> {
    pub system: System,
    pub home: &'a Path,
    pub variables: VariableLookup<'a>,
}

impl Starts<'_> {
    pub fn list_spots(&self, pattern: &PathPattern, moved_by: Option<&MovedBy>) -> Vec<Spot> {
        let all = pattern.components();
        let mut found = Vec::new();
        match pattern.start() {
            Start::Home => {
                found.extend(Spot::start(self.home, all));
                found.extend(self.list_spots_moved_on_linux(all));
            }
            Start::LocalAppData => found.extend(self.list_spots_of_windows(LOCAL_DATA, all)),
            Start::RoamingAppData => found.extend(self.list_spots_of_windows(ROAMING_DATA, all)),
            Start::FilesystemRoot | Start::SystemRoot => {}
        }
        found.extend(moved_by.and_then(|moved_by| self.find_moved_spot(pattern, moved_by)));
        found
    }

    fn list_spots_moved_on_linux(&self, components: &[Component]) -> Vec<Spot> {
        if self.system != System::Linux {
            return Vec::new();
        }
        let moved = FOLDERS_MOVED_ON_LINUX
            .iter()
            .filter_map(|(variable, usual)| {
                let below = leave_out_names(components, usual)?;
                Spot::start(&self.read_folder(variable)?, below)
            });
        moved.collect()
    }

    fn list_spots_of_windows(
        &self,
        (variable, usual): (&str, &str),
        components: &[Component],
    ) -> impl Iterator<Item = Spot> {
        let folders = [Some(self.home.join(usual)), self.read_folder(variable)];
        let folders = folders.into_iter().flatten();
        folders.filter_map(|folder| Spot::start(&folder, components))
    }

    fn find_moved_spot(&self, pattern: &PathPattern, moved_by: &MovedBy) -> Option<Spot> {
        let below = pattern.list_components_below(&moved_by.replaces)?;
        let folder = self.read_folder(&moved_by.variable)?;
        Some(Spot {
            moved_to: Some(MovedTo {
                variable: moved_by.variable.clone(),
                folder: folder.clone(),
            }),
            ..Spot::start(&folder, below)?
        })
    }

    fn read_folder(&self, variable: &str) -> Option<PathBuf> {
        let folder = (self.variables)(variable).map(PathBuf::from)?;
        folder.is_absolute().then_some(folder)
    }
}

impl Spot {
    fn start(folder: &Path, below: &[Component]) -> Option<Self> {
        let mut names = below.iter().map_while(|component| match component {
            Component::Name(name) => Some(name),
            Component::Wildcard => None,
        });
        let fixed_part = names
            .by_ref()
            .fold(folder.to_path_buf(), |folder, name| folder.join(name));
        let first_wildcard = below
            .iter()
            .position(|component| *component == Component::Wildcard);
        let Some(first_wildcard) = first_wildcard else {
            return Some(Self {
                folder: fixed_part.parent()?.to_path_buf(),
                steps: vec![Step::Name(fixed_part.file_name()?.to_os_string())],
                moved_to: None,
            });
        };
        let steps = below[first_wildcard..]
            .iter()
            .map(|component| match component {
                Component::Name(name) => Step::Name(name.into()),
                Component::Wildcard => Step::AnyName,
            });
        Some(Self {
            folder: fixed_part,
            steps: steps.collect(),
            moved_to: None,
        })
    }

    pub fn write_first_place(&self) -> PathBuf {
        match self.steps.first() {
            Some(Step::Name(name)) => self.folder.join(name),
            Some(Step::AnyName) | None => self.folder.clone(),
        }
    }
}

fn leave_out_names<'a>(components: &'a [Component], names: &[&str]) -> Option<&'a [Component]> {
    let (first, below) = components.split_at_checked(names.len())?;
    let mut pairs = first.iter().zip(names);
    pairs
        .all(|(component, expected)| matches!(component, Component::Name(name) if name == expected))
        .then_some(below)
}
