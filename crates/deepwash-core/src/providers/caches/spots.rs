use std::ffi::OsString;
use std::path::{Path, PathBuf};

use super::moved_folders::{MovedFolder, Trust};
use super::places::Remark;
use crate::platform::VariableLookup;
use crate::rules::{Component, MovedBy, PathPattern, Start};

const LOCAL_DATA: &str = "AppData/Local";
const ROAMING_DATA: &str = "AppData/Roaming";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    Name(OsString),
    AnyName,
}

pub struct Spot {
    pub folder: PathBuf,
    pub steps: Vec<Step>,
    pub moved_to: Option<MovedTo>,
    pub moved_outside_by: Option<&'static str>,
}

pub struct MovedTo {
    pub variable: String,
    pub folder: PathBuf,
}

pub struct Starts<'a> {
    pub home: &'a Path,
    pub moved_folders: &'a [MovedFolder],
    pub variables: VariableLookup<'a>,
}

impl Starts<'_> {
    pub fn list_spots(&self, pattern: &PathPattern, moved_by: Option<&MovedBy>) -> Vec<Spot> {
        let usual = match pattern.start() {
            Start::Home => Some(self.home.to_path_buf()),
            Start::LocalAppData => Some(self.home.join(LOCAL_DATA)),
            Start::RoamingAppData => Some(self.home.join(ROAMING_DATA)),
            Start::FilesystemRoot | Start::SystemRoot => None,
        };
        let usual = usual.and_then(|folder| Spot::start(&folder, pattern.components()));
        let moved = self.moved_folders.iter().filter_map(|moved| {
            let below = find_part_below(pattern, moved.usual)?;
            let moved_outside_by = match moved.trust {
                Trust::Strange => return None,
                Trust::InsideTheHome => None,
                Trust::OutsideTheHome => Some(moved.variable),
            };
            Some(Spot {
                moved_outside_by,
                ..Spot::start(&moved.folder, below)?
            })
        });
        let by_its_own = moved_by.and_then(|moved_by| self.find_moved_spot(pattern, moved_by));
        usual.into_iter().chain(moved).chain(by_its_own).collect()
    }

    pub fn list_strange_folders(&self, pattern: &PathPattern) -> impl Iterator<Item = Remark> {
        let moved = self.moved_folders.iter();
        let strange = moved.filter(|moved| {
            moved.trust == Trust::Strange && find_part_below(pattern, moved.usual).is_some()
        });
        strange.map(|moved| Remark::StrangeVariable {
            variable: moved.variable,
            folder: moved.folder.clone(),
        })
    }

    fn find_moved_spot(&self, pattern: &PathPattern, moved_by: &MovedBy) -> Option<Spot> {
        let below = pattern.list_components_below(&moved_by.replaces)?;
        let folder = (self.variables)(&moved_by.variable).map(PathBuf::from)?;
        if !folder.is_absolute() {
            return None;
        }
        Some(Spot {
            moved_to: Some(MovedTo {
                variable: moved_by.variable.clone(),
                folder: folder.clone(),
            }),
            ..Spot::start(&folder, below)?
        })
    }
}

fn find_part_below<'a>(pattern: &'a PathPattern, usual: &str) -> Option<&'a [Component]> {
    let components = pattern.components();
    match pattern.start() {
        Start::LocalAppData => (usual == LOCAL_DATA).then_some(components),
        Start::RoamingAppData => (usual == ROAMING_DATA).then_some(components),
        Start::Home => leave_out_names(components, usual),
        Start::FilesystemRoot | Start::SystemRoot => None,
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
                moved_outside_by: None,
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
            moved_outside_by: None,
        })
    }

    pub fn write_first_place(&self) -> PathBuf {
        match self.steps.first() {
            Some(Step::Name(name)) => self.folder.join(name),
            Some(Step::AnyName) | None => self.folder.clone(),
        }
    }
}

fn leave_out_names<'a>(components: &'a [Component], folder: &str) -> Option<&'a [Component]> {
    let names: Vec<&str> = folder.split('/').collect();
    let (first, below) = components.split_at_checked(names.len())?;
    let mut pairs = first.iter().zip(names);
    pairs
        .all(|(component, expected)| matches!(component, Component::Name(name) if name == expected))
        .then_some(below)
}
