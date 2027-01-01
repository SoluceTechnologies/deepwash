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
    pub is_usual: bool,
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
        let usual = self.find_usual_folder(pattern.start());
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
                is_usual: false,
                ..Spot::start(&moved.folder, below)?
            })
        });
        let by_its_own = moved_by.and_then(|moved_by| self.find_moved_spot(pattern, moved_by));
        usual.into_iter().chain(moved).chain(by_its_own).collect()
    }

    fn find_usual_folder(&self, start: Start) -> Option<PathBuf> {
        match start {
            Start::Home => Some(self.home.to_path_buf()),
            Start::LocalAppData => Some(self.home.join(LOCAL_DATA)),
            Start::RoamingAppData => Some(self.home.join(ROAMING_DATA)),
            Start::FilesystemRoot | Start::SystemRoot => None,
        }
    }

    fn read_folder(&self, moved_by: &MovedBy) -> Option<PathBuf> {
        let folder = (self.variables)(&moved_by.variable);
        folder.filter(|value| !value.is_empty()).map(PathBuf::from)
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

    pub fn list_places_of_a_link(
        &self,
        pattern: &PathPattern,
        moved_by: Option<&MovedBy>,
    ) -> Result<Vec<PathBuf>, String> {
        let mut places: Vec<PathBuf> = Vec::new();
        if let Some(folder) = self.find_usual_folder(pattern.start()) {
            places.push(join_names(&folder, pattern.components()));
        }
        for moved in self.moved_folders {
            if let Some(below) = find_part_below(pattern, moved.usual) {
                places.push(find_link_below(moved.variable, &moved.folder, below)?);
            }
        }
        if let Some(moved_by) = moved_by
            && let Some(below) = pattern.list_components_below(&moved_by.replaces)
            && let Some(folder) = self.read_folder(moved_by)
        {
            places.push(find_link_below(&moved_by.variable, &folder, below)?);
        }
        Ok(places)
    }

    fn find_moved_spot(&self, pattern: &PathPattern, moved_by: &MovedBy) -> Option<Spot> {
        let below = pattern.list_components_below(&moved_by.replaces)?;
        let folder = self.read_folder(moved_by)?;
        if !folder.is_absolute() {
            return None;
        }
        Some(Spot {
            moved_to: Some(MovedTo {
                variable: moved_by.variable.clone(),
                folder: folder.clone(),
            }),
            is_usual: false,
            ..Spot::start(&folder, below)?
        })
    }
}

fn find_link_below(variable: &str, folder: &Path, below: &[Component]) -> Result<PathBuf, String> {
    if folder.is_absolute() {
        Ok(join_names(folder, below))
    } else {
        Err(format!("{variable} is no full path"))
    }
}

fn join_names(folder: &Path, components: &[Component]) -> PathBuf {
    let names = components.iter().map_while(|component| match component {
        Component::Name(name) => Some(name),
        Component::Wildcard => None,
    });
    names.fold(folder.to_path_buf(), |folder, name| folder.join(name))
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
        let fixed_part = join_names(folder, below);
        let first_wildcard = below
            .iter()
            .position(|component| *component == Component::Wildcard);
        let Some(first_wildcard) = first_wildcard else {
            return Some(Self {
                folder: fixed_part.parent()?.to_path_buf(),
                steps: vec![Step::Name(fixed_part.file_name()?.to_os_string())],
                moved_to: None,
                moved_outside_by: None,
                is_usual: true,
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
            is_usual: true,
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
