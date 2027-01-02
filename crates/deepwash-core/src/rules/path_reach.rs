use super::{Component, PathPattern, PathProblem, Start};
use crate::safety::System;

const FEWEST_COMPONENTS_BELOW_HOME: usize = 2;
const TRASH_OF_MACOS: &str = ".Trash";
const TEMPORARY_FOLDER_OF_WINDOWS: &str = "Temp";
const FOLDERS_THAT_PROGRAMS_SHARE: [&str; 27] = [
    ".cache",
    ".config",
    ".config/autostart",
    ".local/bin",
    ".local/lib",
    ".local/share",
    ".local/share/applications",
    ".local/share/fonts",
    ".local/state",
    ".var/app",
    "AppData/Local/Microsoft",
    "AppData/Local/Packages",
    "AppData/Local/Programs",
    "AppData/Local/Temp",
    "AppData/LocalLow",
    "AppData/Roaming/Microsoft",
    "Library/Application Support",
    "Library/Caches",
    "Library/Containers",
    "Library/Developer",
    "Library/Group Containers",
    "Library/HTTPStorages",
    "Library/Logs",
    "Library/WebKit",
    "go/bin",
    "go/src",
    "snap",
];
const FOLDERS_ACCEPTED_BELOW_LIBRARY: [&str; 10] = [
    "Caches",
    "Logs",
    "Application Support",
    "Containers",
    "Group Containers",
    "Developer",
    "HTTPStorages",
    "WebKit",
    "pnpm",
    "Android",
];
const FOLDERS_NAMED_BY_A_VARIABLE: [(&str, &str); 2] = [
    ("AppData/Local", "%LOCALAPPDATA%/"),
    ("AppData/Roaming", "%APPDATA%/"),
];

pub(super) fn check_first_names(system: System, pattern: &PathPattern) -> Result<(), PathProblem> {
    let Some(Component::Name(name)) = pattern.components().first() else {
        return Err(PathProblem::WildcardFirst);
    };
    let may_be_of_the_person = match name.as_str() {
        _ if pattern.start() != Start::Home => false,
        "go" | "snap" => false,
        "Library" => system != System::MacOs,
        "AppData" => system != System::Windows,
        name => !name.starts_with('.'),
    };
    if may_be_of_the_person {
        return Err(PathProblem::FolderOfThePerson(name.clone()));
    }
    let is_library = pattern.start() == Start::Home && name == "Library";
    match pattern.components().get(1) {
        Some(Component::Name(below))
            if is_library && !FOLDERS_ACCEPTED_BELOW_LIBRARY.contains(&below.as_str()) =>
        {
            Err(PathProblem::ClosedFolderOfLibrary(below.clone()))
        }
        _ => Ok(()),
    }
}

pub(super) fn describe_folders_accepted_below_library() -> String {
    let folders = FOLDERS_ACCEPTED_BELOW_LIBRARY.map(|folder| format!("'Library/{folder}'"));
    folders.join(", ")
}

pub(super) fn check_reach(system: System, pattern: &PathPattern) -> Result<(), PathProblem> {
    if system == System::MacOs && is_the_trash(pattern) || is_in_the_temporary_folder(pattern) {
        return Ok(());
    }
    let is_below_home = pattern.start() == Start::Home;
    if is_below_home && pattern.components().len() < FEWEST_COMPONENTS_BELOW_HOME {
        return Err(PathProblem::TooFewNames);
    }
    if let Some(folder) = find_shared_folder(pattern) {
        return Err(PathProblem::SharedFolder(folder));
    }
    match find_variable_to_write(pattern) {
        Some(variable) => Err(PathProblem::OtherSpelling(variable)),
        None => Ok(()),
    }
}

fn is_the_trash(pattern: &PathPattern) -> bool {
    let trash = [Component::Name(TRASH_OF_MACOS.into())];
    pattern.start() == Start::Home && *pattern.components() == trash
}

fn is_in_the_temporary_folder(pattern: &PathPattern) -> bool {
    let entries = [
        Component::Name(TEMPORARY_FOLDER_OF_WINDOWS.into()),
        Component::Wildcard,
    ];
    pattern.start() == Start::LocalAppData && *pattern.components() == entries
}

fn find_shared_folder(pattern: &PathPattern) -> Option<&'static str> {
    let start = match pattern.start() {
        Start::Home => "",
        Start::LocalAppData => "AppData/Local/",
        Start::RoamingAppData => "AppData/Roaming/",
        Start::FilesystemRoot | Start::SystemRoot => return None,
    };
    let names_before_a_wildcard = pattern.list_fixed_components();
    FOLDERS_THAT_PROGRAMS_SHARE.into_iter().find(|folder| {
        let below = folder.strip_prefix(start);
        below.is_some_and(|below| is_or_holds(names_before_a_wildcard, below))
    })
}

fn is_or_holds(components: &[Component], folder: &str) -> bool {
    components.len() <= folder.split('/').count() && agree(components, folder)
}

fn find_variable_to_write(pattern: &PathPattern) -> Option<&'static str> {
    if pattern.start() != Start::Home {
        return None;
    }
    let mut folders = FOLDERS_NAMED_BY_A_VARIABLE.into_iter();
    let found = folders.find(|(folder, _)| agree(pattern.components(), folder));
    found.map(|(_, variable)| variable)
}

fn agree(components: &[Component], folder: &str) -> bool {
    let mut pairs = components.iter().zip(folder.split('/'));
    pairs.all(|(component, expected)| match component {
        Component::Name(name) => name.eq_ignore_ascii_case(expected),
        Component::Wildcard => false,
    })
}
