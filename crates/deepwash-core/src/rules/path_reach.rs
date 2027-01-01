use super::{Component, PathPattern, PathProblem, Start};
use crate::safety::System;

const FEWEST_COMPONENTS_BELOW_HOME: usize = 2;
const FEWEST_NAMES_BELOW_THE_ROOT: usize = 2;
const FOLDERS_THAT_PROGRAMS_SHARE: [&str; 16] = [
    ".cache",
    ".config",
    ".local/share",
    ".local/state",
    ".var/app",
    "AppData",
    "AppData/Local",
    "AppData/LocalLow",
    "AppData/Roaming",
    "Library",
    "Library/Application Support",
    "Library/Caches",
    "Library/Containers",
    "Library/Group Containers",
    "Library/Logs",
    "snap",
];
const FOLDERS_NAMED_BY_A_VARIABLE: [(&str, &str); 2] = [
    ("AppData/Local", "%LOCALAPPDATA%/"),
    ("AppData/Roaming", "%APPDATA%/"),
];

pub(super) fn check_reach(system: System, pattern: &PathPattern) -> Result<(), PathProblem> {
    if pattern.list_fixed_components().is_empty() {
        return Err(PathProblem::WildcardFirst);
    }
    check_length(pattern)?;
    if let Some(folder) = find_shared_folder(pattern) {
        return Err(PathProblem::SharedFolder(folder));
    }
    if system == System::Windows
        && let Some(variable) = find_variable_to_write(pattern)
    {
        return Err(PathProblem::OtherSpelling(variable));
    }
    Ok(())
}

fn check_length(pattern: &PathPattern) -> Result<(), PathProblem> {
    let names = pattern.list_fixed_components().len();
    match pattern.start() {
        Start::Home if pattern.components().len() < FEWEST_COMPONENTS_BELOW_HOME => {
            Err(PathProblem::TooFewNames("~/.tool/cache"))
        }
        Start::FilesystemRoot if names < FEWEST_NAMES_BELOW_THE_ROOT => {
            Err(PathProblem::TooFewNames("/Library/Caches/*"))
        }
        _ => Ok(()),
    }
}

fn find_shared_folder(pattern: &PathPattern) -> Option<&'static str> {
    let components = list_components_below_home(pattern)?;
    let mut folders = FOLDERS_THAT_PROGRAMS_SHARE.into_iter();
    folders.find(|folder| {
        let mut below = components.iter().skip(folder.split('/').count());
        can_match(components, folder) && below.all(Component::is_wildcard)
    })
}

fn find_variable_to_write(pattern: &PathPattern) -> Option<&'static str> {
    let components = list_components_below_home(pattern)?;
    let mut folders = FOLDERS_NAMED_BY_A_VARIABLE.into_iter();
    let found = folders.find(|(folder, _)| can_match(components, folder));
    found.map(|(_, variable)| variable)
}

fn list_components_below_home(pattern: &PathPattern) -> Option<&[Component]> {
    (pattern.start() == Start::Home).then(|| pattern.components())
}

fn can_match(components: &[Component], folder: &str) -> bool {
    let mut pairs = components.iter().zip(folder.split('/'));
    pairs.all(|(component, expected)| match component {
        Component::Name(name) => name.eq_ignore_ascii_case(expected),
        Component::Wildcard => true,
    })
}
