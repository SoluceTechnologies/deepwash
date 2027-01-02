use std::ffi::OsStr;
use std::path::Path;

use crate::platform::{DirEntryMeta, Kind};

const TOOL_PLACES_IN_HOME: [&str; 7] = [
    "Library",
    "AppData",
    "snap",
    "scoop",
    "go/pkg",
    "Android/Sdk",
    "Android/sdk",
];
const TOOL_NAMES: [&str; 2] = ["emsdk", "google-cloud-sdk"];
const APPLICATION_ENDING: &[u8] = b".app";
const PACKAGE_FOLDERS: [&str; 3] = ["node_modules", "site-packages", "dist-packages"];
const AGENT_FOLDERS: [&str; 3] = [".claude", ".codex", ".grok"];
const AGENT_WORKTREES: &str = "worktrees";
const PYTHON_ENVIRONMENT_FILE: &str = "pyvenv.cfg";
const CONDA_ENVIRONMENT_FOLDER: &str = "conda-meta";

pub fn is_installed_software(home: &Path, folder: &Path, name: &OsStr) -> bool {
    let is_in_agent_folder = folder.file_name().is_some_and(is_agent_folder);
    if is_in_agent_folder && name != AGENT_WORKTREES {
        return true;
    }
    let is_home = folder == home;
    if is_home && is_hidden(name) && !is_agent_folder(name) {
        return true;
    }
    let is_near_home = is_home || folder.parent() == Some(home);
    TOOL_NAMES.iter().any(|tool| name == *tool)
        || name.as_encoded_bytes().ends_with(APPLICATION_ENDING)
        || is_near_home && is_tool_place(home, folder, name)
}

pub fn is_inside_installed_software(home: &Path, path: &Path) -> bool {
    let Ok(steps) = path.strip_prefix(home) else {
        return false;
    };
    let mut folder = home.to_path_buf();
    steps.iter().any(|name| {
        let is_installed = is_installed_software(home, &folder, name);
        folder.push(name);
        is_installed
    })
}

pub fn may_hold_projects(name: &OsStr) -> bool {
    let is_package_folder = PACKAGE_FOLDERS.iter().any(|folder| name == *folder);
    !is_package_folder && (!is_hidden(name) || is_agent_folder(name))
}

pub fn is_environment(listing: &[DirEntryMeta]) -> bool {
    listing.iter().any(|entry| match entry.meta.kind {
        Kind::File => entry.name == PYTHON_ENVIRONMENT_FILE,
        Kind::Dir => entry.name == CONDA_ENVIRONMENT_FOLDER,
        Kind::Other if !entry.meta.was_asked() => {
            entry.name == PYTHON_ENVIRONMENT_FILE || entry.name == CONDA_ENVIRONMENT_FOLDER
        }
        Kind::Symlink | Kind::Other => false,
    })
}

fn is_tool_place(home: &Path, folder: &Path, name: &OsStr) -> bool {
    folder.strip_prefix(home).is_ok_and(|inside_home| {
        let place = inside_home.join(name);
        TOOL_PLACES_IN_HOME
            .iter()
            .any(|tool| place == Path::new(tool))
    })
}

pub fn is_agent_folder(name: &OsStr) -> bool {
    AGENT_FOLDERS.iter().any(|agent| name == *agent)
}

pub fn is_hidden(name: &OsStr) -> bool {
    name.as_encoded_bytes().starts_with(b".")
}
