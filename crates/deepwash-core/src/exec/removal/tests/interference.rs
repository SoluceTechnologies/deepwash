use std::fs;
use std::path::{Path, PathBuf};

use super::fixtures::Project;
use crate::exec::removal::race::{Step, interfere};
use crate::exec::removal::{RemovalError, remove_path};
use crate::safety::Cleared;

pub struct Precious {
    pub folder: PathBuf,
    pub files: Vec<PathBuf>,
}

impl Precious {
    pub fn create(project: &Project) -> Self {
        let files = [
            "precious/app/target/debug/deps/app.o",
            "precious/app/target/debug/app",
            "precious/app/target/file",
            "precious/app/target/debug/precious",
        ]
        .map(|file| project.home.create_file(file));
        Self {
            folder: project.home.path("precious/app"),
            files: files.into(),
        }
    }

    pub fn assert_is_intact(&self) {
        for file in &self.files {
            assert_eq!(fs::read_to_string(file).unwrap(), "content");
        }
    }
}

pub fn replace_by_link(path: &Path, target: &Path) {
    fs::rename(path, path.with_file_name("moved-away")).unwrap();
    link_folder(path, target);
}

#[cfg(unix)]
pub fn link_folder(link: &Path, target: &Path) {
    std::os::unix::fs::symlink(target, link).unwrap();
}

#[cfg(windows)]
pub fn link_folder(link: &Path, target: &Path) {
    let use_backslashes = |path: &Path| path.to_str().unwrap().replace('/', r"\");
    let status = std::process::Command::new("cmd")
        .args(["/c", "mklink", "/J"])
        .args([link, target].map(use_backslashes))
        .status()
        .unwrap();
    assert!(status.success());
}

pub fn remove_with_interference(
    project: &Project,
    wanted: Step,
    change: impl FnOnce() + 'static,
) -> Result<(), RemovalError> {
    interfere_once(project.clear(&project.target), wanted, change)
}

pub fn interfere_once(
    cleared: Cleared,
    wanted: Step,
    change: impl FnOnce() + 'static,
) -> Result<(), RemovalError> {
    let mut change = Some(change);
    let (outcome, happened) = interfere(
        move |step| {
            if step == wanted
                && let Some(change) = change.take()
            {
                change();
            }
        },
        || remove_path(cleared),
    );
    assert!(happened.contains(&wanted), "{wanted:?} was never reached");
    outcome
}
