use std::env;
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};

use crate::platform::resolve_path;

pub(crate) const REPOSITORY_MARK: &str = ".git";

pub(in crate::exec) struct Surroundings {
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

    fn accept(&self, program: &Path) -> bool {
        !self.hold(program) && !self.hold(&resolve(program))
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(in crate::exec) enum NotFound {
    Nowhere,
    OnlyAt(PathBuf),
}

pub(in crate::exec) fn find_program(
    file_name: &str,
    search_path: &OsStr,
    surroundings: &Surroundings,
) -> Result<PathBuf, NotFound> {
    let folders = env::split_paths(search_path).filter(|folder| folder.is_absolute());
    let programs = folders.map(|folder| resolve(&folder).join(file_name));
    let mut refused = None;
    for program in programs.filter(|program| is_executable(program)) {
        if !surroundings.accept(&program) {
            refused.get_or_insert(program);
        } else if let Some(program) = avoid_apple_stub(program) {
            return Ok(program);
        }
    }
    Err(refused.map_or(NotFound::Nowhere, NotFound::OnlyAt))
}

#[cfg(unix)]
pub(crate) fn is_ssh_trusted() -> bool {
    let surroundings = Surroundings::new(None, env::current_dir().ok().as_deref());
    let search_path = env::var_os("PATH").unwrap_or_default();
    is_every_program_trusted("ssh", &search_path, &surroundings)
}

#[cfg(unix)]
pub(super) fn is_every_program_trusted(
    file_name: &str,
    search_path: &OsStr,
    surroundings: &Surroundings,
) -> bool {
    let folders: Vec<PathBuf> = env::split_paths(search_path).collect();
    let programs = folders.iter().map(|folder| resolve(folder).join(file_name));
    let programs: Vec<PathBuf> = programs.filter(|program| is_executable(program)).collect();
    folders.iter().all(|folder| folder.is_absolute())
        && !programs.is_empty()
        && programs.iter().all(|program| surroundings.accept(program))
}

#[cfg(target_os = "macos")]
fn avoid_apple_stub(program: PathBuf) -> Option<PathBuf> {
    super::apple_stub::avoid_stub(program)
}

#[cfg(not(target_os = "macos"))]
fn avoid_apple_stub(program: PathBuf) -> Option<PathBuf> {
    Some(program)
}

fn find_repository(folder: &Path) -> Option<PathBuf> {
    folder
        .ancestors()
        .find(|ancestor| fs::symlink_metadata(ancestor.join(REPOSITORY_MARK)).is_ok())
        .map(Path::to_path_buf)
}

pub(super) fn resolve(path: &Path) -> PathBuf {
    resolve_path(path).unwrap_or_else(|_| path.to_path_buf())
}

pub(in crate::exec) fn is_executable(file: &Path) -> bool {
    if !file.is_file() {
        return false;
    }
    #[cfg(unix)]
    return rustix::fs::access(file, rustix::fs::Access::EXEC_OK).is_ok();
    #[cfg(windows)]
    return true;
}
