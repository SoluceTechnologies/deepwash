use std::env;
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};

use crate::platform::resolve_path;

const REPOSITORY_MARK: &str = ".git";

pub(super) struct Surroundings {
    examined: Option<PathBuf>,
    current: Option<PathBuf>,
}

impl Surroundings {
    pub fn new(examined: Option<&Path>, current: Option<&Path>) -> Self {
        let current = current.map(resolve);
        let examined = match examined.map(resolve) {
            Some(folder) => Some(find_repository(&folder).unwrap_or(folder)),
            None => current.as_deref().and_then(find_repository),
        };
        Self { examined, current }
    }

    fn hold(&self, program: &Path) -> bool {
        let is_examined = |folder: &PathBuf| program.starts_with(folder);
        let is_current = |folder: &PathBuf| program.parent() == Some(folder);
        self.examined.as_ref().is_some_and(is_examined)
            || self.current.as_ref().is_some_and(is_current)
    }
}

pub(super) fn find_program(
    file_name: &str,
    search_path: &OsStr,
    surroundings: &Surroundings,
) -> Option<PathBuf> {
    env::split_paths(search_path)
        .filter(|folder| folder.is_absolute())
        .map(|folder| resolve(&folder).join(file_name))
        .filter(|program| {
            is_executable(program)
                && !surroundings.hold(program)
                && !surroundings.hold(&resolve(program))
        })
        .find_map(avoid_apple_stub)
}

#[cfg(unix)]
pub(crate) fn is_ssh_trusted() -> bool {
    let surroundings = Surroundings::new(None, env::current_dir().ok().as_deref());
    let search_path = env::var_os("PATH").unwrap_or_default();
    is_first_found_trusted("ssh", &search_path, &surroundings)
}

#[cfg(unix)]
pub(super) fn is_first_found_trusted(
    file_name: &str,
    search_path: &OsStr,
    surroundings: &Surroundings,
) -> bool {
    let first_found = env::split_paths(search_path)
        .map(|folder| folder.join(file_name))
        .find(|program| is_executable(program));
    let trusted = find_program(file_name, search_path, surroundings);
    first_found.is_some() && first_found.as_deref().map(resolve) == trusted.as_deref().map(resolve)
}

#[cfg(target_os = "macos")]
fn avoid_apple_stub(program: PathBuf) -> Option<PathBuf> {
    super::apple_stub::avoid_stub(program)
}

#[cfg(not(target_os = "macos"))]
fn avoid_apple_stub(program: PathBuf) -> Option<PathBuf> {
    Some(program)
}

pub(crate) fn find_repository(folder: &Path) -> Option<PathBuf> {
    folder
        .ancestors()
        .find(|ancestor| fs::symlink_metadata(ancestor.join(REPOSITORY_MARK)).is_ok())
        .map(Path::to_path_buf)
}

pub(super) fn resolve(path: &Path) -> PathBuf {
    resolve_path(path).unwrap_or_else(|_| path.to_path_buf())
}

pub(super) fn is_executable(file: &Path) -> bool {
    if !file.is_file() {
        return false;
    }
    #[cfg(unix)]
    return rustix::fs::access(file, rustix::fs::Access::EXEC_OK).is_ok();
    #[cfg(windows)]
    return true;
}
