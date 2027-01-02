use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::git;
use crate::layout::{
    ARTIFACTS, EXTENSION_TRAP, GIT_PROJECTS, HOME_FILES, PROJECT_FILES, PROJECT_TRAPS,
    place_in_project_set,
};

pub fn write_home_files(root: &Path) -> io::Result<()> {
    for (path, contents) in HOME_FILES {
        write_file(&root.join(path), contents)?;
    }
    Ok(())
}

pub fn write_project_sets(root: &Path, set_count: u64) -> io::Result<()> {
    for set_index in 0..set_count {
        for (path, contents) in PROJECT_FILES {
            write_file(&root.join(place_in_project_set(path, set_index)), contents)?;
        }
        for project in GIT_PROJECTS {
            let project_folder = root.join(place_in_project_set(project, set_index));
            git::create_repository_with_index(&project_folder)?;
        }
    }
    Ok(())
}

pub fn list_artifacts(set_count: u64) -> Vec<PathBuf> {
    let mut artifacts = list_in_every_set(ARTIFACTS, set_count);
    artifacts.sort();
    artifacts
}

pub fn list_traps(set_count: u64) -> Vec<PathBuf> {
    let mut traps = list_in_every_set(PROJECT_TRAPS, set_count);
    traps.push(PathBuf::from(EXTENSION_TRAP));
    traps.sort();
    traps
}

fn list_in_every_set(paths_in_project: &[&str], set_count: u64) -> Vec<PathBuf> {
    (0..set_count)
        .flat_map(|set_index| {
            paths_in_project
                .iter()
                .map(move |path| PathBuf::from(place_in_project_set(path, set_index)))
        })
        .collect()
}

fn write_file(path: &Path, contents: &str) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    fs::write(path, contents)
}
