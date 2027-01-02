use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::platform::{VariableLookup, normalize_for_comparison};
use crate::safety::System;

pub type PathResolver<'a> = &'a dyn Fn(&Path) -> PathBuf;

const DATA_FOLDER: &str = "XDG_DATA_HOME";
const ON_LINUX: [(&str, &str); 4] = [
    ("XDG_CACHE_HOME", ".cache"),
    ("XDG_CONFIG_HOME", ".config"),
    (DATA_FOLDER, ".local/share"),
    ("XDG_STATE_HOME", ".local/state"),
];
const ON_WINDOWS: [(&str, &str); 2] = [
    ("LOCALAPPDATA", "AppData/Local"),
    ("APPDATA", "AppData/Roaming"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trust {
    InsideTheHome,
    OutsideTheHome,
    Strange,
}

pub struct MovedFolder {
    pub variable: &'static str,
    pub usual: &'static str,
    pub folder: PathBuf,
    pub trust: Trust,
}

pub struct SharedFolder {
    pub variable: &'static str,
    pub folder: PathBuf,
}

pub struct FolderVariables {
    pub moved: Vec<MovedFolder>,
    pub shared: Vec<SharedFolder>,
}

struct Given {
    variable: &'static str,
    usual: &'static str,
    usual_place: PathBuf,
    moved_to: Option<PathBuf>,
}

pub fn read_folder_variables(
    system: System,
    home: &Path,
    variables: VariableLookup,
    resolve: PathResolver,
) -> FolderVariables {
    let table: &[(&str, &str)] = match system {
        System::Linux => &ON_LINUX,
        System::Windows => &ON_WINDOWS,
        System::MacOs => &[],
    };
    let given = table.iter().map(|(variable, usual)| Given {
        variable,
        usual,
        usual_place: resolve(&home.join(usual)),
        moved_to: variables(variable)
            .filter(|value| !value.is_empty())
            .map(|value| read_place(value, resolve)),
    });
    let given: Vec<Given> = given.collect();
    let moved = given.iter().filter_map(|own| {
        let folder = own.moved_to.clone()?;
        let is_usual =
            is_at_or_below(&folder, &own.usual_place) && is_at_or_below(&own.usual_place, &folder);
        (!is_usual).then(|| MovedFolder {
            variable: own.variable,
            usual: own.usual,
            trust: judge(&folder, own, &given, home),
            folder,
        })
    });
    let moved: Vec<MovedFolder> = moved.collect();
    FolderVariables {
        shared: list_shared_folders(&given, &moved),
        moved,
    }
}

#[cfg(target_os = "linux")]
pub fn find_moved_data_folder(home: &Path, variables: VariableLookup) -> Option<MovedFolder> {
    let found = read_folder_variables(
        System::Linux,
        home,
        variables,
        &crate::safety::resolve_existing_part,
    );
    let mut moved = found.moved.into_iter();
    moved.find(|moved| moved.variable == DATA_FOLDER && moved.folder.is_absolute())
}

fn list_shared_folders(given: &[Given], moved: &[MovedFolder]) -> Vec<SharedFolder> {
    let usual = given
        .iter()
        .map(|own| (own.variable, &own.usual_place, false));
    let searched = moved.iter().filter(|moved| moved.trust != Trust::Strange);
    let searched = searched.map(|moved| (moved.variable, &moved.folder, true));
    let mut shared = Vec::new();
    for (owner, folder, is_moved) in usual.chain(searched) {
        for other in given.iter().filter(|other| other.variable != owner) {
            let moved_to = other.moved_to.as_ref();
            let leads_here = moved_to.is_some_and(|place| is_at_or_below(place, folder));
            let holds_usual_place = is_moved && is_at_or_below(&other.usual_place, folder);
            if leads_here || holds_usual_place {
                shared.push(SharedFolder {
                    variable: if leads_here { other.variable } else { owner },
                    folder: folder.clone(),
                });
            }
        }
    }
    shared
}

fn read_place(value: OsString, resolve: PathResolver) -> PathBuf {
    let folder = PathBuf::from(value);
    if folder.is_absolute() {
        resolve(&folder)
    } else {
        folder
    }
}

fn judge(folder: &Path, own: &Given, all: &[Given], home: &Path) -> Trust {
    let others = all.iter().filter(|other| other.variable != own.variable);
    let places = others.flat_map(|other| other.moved_to.iter().chain([&other.usual_place]));
    let mut places = places.filter(|place| place.is_absolute());
    let is_of_another_use = places.any(|place| is_at_or_below(folder, place));
    if !folder.is_absolute() || is_at_or_below(home, folder) || is_of_another_use {
        Trust::Strange
    } else if !is_at_or_below(folder, home) {
        Trust::OutsideTheHome
    } else if is_below_a_hidden_folder(folder, home) {
        Trust::InsideTheHome
    } else {
        Trust::Strange
    }
}

fn is_below_a_hidden_folder(folder: &Path, home: &Path) -> bool {
    let first_name = folder.iter().nth(home.iter().count());
    first_name.is_some_and(|name| name.as_encoded_bytes().starts_with(b"."))
}

pub fn is_at_or_below(path: &Path, folder: &Path) -> bool {
    normalize_for_comparison(path).starts_with(normalize_for_comparison(folder))
}
