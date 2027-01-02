use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use tempfile::TempDir;

use crate::exec::probe::{ProbeError, Program, probe};
use crate::model::CancelToken;
use crate::platform::resolve_path;
use crate::test_git::run_git;

pub const LONG_ENOUGH: Duration = Duration::from_secs(30);

pub struct Repository {
    sandbox: TempDir,
}

impl Repository {
    pub fn new() -> Self {
        let repository = Self {
            sandbox: TempDir::new().unwrap(),
        };
        fs::create_dir(repository.folder()).unwrap();
        repository.git(&["init", "-q", "--template="]);
        repository.write("tracked.txt", "first");
        repository.git(&["add", "tracked.txt"]);
        repository.git(&["commit", "-q", "-m", "first"]);
        repository
    }

    pub fn outer_folder(&self) -> PathBuf {
        resolve_path(self.sandbox.path()).unwrap()
    }

    pub fn folder(&self) -> PathBuf {
        self.outer_folder().join("repository")
    }

    pub fn write(&self, name: &str, content: &str) -> PathBuf {
        let file = self.folder().join(name);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, content).unwrap();
        file
    }

    pub fn git(&self, arguments: &[&str]) -> String {
        run_git(&self.folder(), arguments)
    }

    pub fn probe(&self, arguments: &[&str]) -> Result<String, ProbeError> {
        probe_in(&self.folder(), arguments)
    }
}

pub fn probe_in(folder: &Path, arguments: &[&str]) -> Result<String, ProbeError> {
    let arguments: Vec<&OsStr> = arguments.iter().map(OsStr::new).collect();
    let output = probe(
        Program::Git,
        &arguments,
        Some(folder),
        LONG_ENOUGH,
        &CancelToken::new(),
    )?;
    Ok(String::from_utf8(output).unwrap())
}
