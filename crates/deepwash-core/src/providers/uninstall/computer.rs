use std::collections::HashSet;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use super::Search;
use crate::applications::{Application, Installed, Source, Times, list_installed_and_tell};
use crate::config;
use crate::exec::{DEBIAN_FILES, OwnerTools, PACMAN_FILES, RPM_FILES, ask, read_other_programs};
use crate::model::{CancelToken, Target};
use crate::platform::{Dirs, RunningPrograms};
use crate::safety::{Gate, System};
use crate::sanitize::clean_text;
use crate::scan::Walker;

pub(super) type ListFiles<'a> =
    &'a (dyn Fn(Source, &[&str]) -> Result<Vec<PathBuf>, String> + Sync);

pub(super) type OfferThroughWindows<'a> =
    &'a (dyn Fn(&Application) -> Result<Target, String> + Sync);

pub(super) struct Computer<'a> {
    pub system: System,
    pub home: &'a Path,
    pub installed: &'a Installed,
    pub search: &'a Search<'a>,
    pub gate: &'a Gate,
    pub walker: &'a Walker,
    pub tools: &'a OwnerTools,
    pub programs: Option<&'a RunningPrograms>,
    pub list_files: ListFiles<'a>,
    pub offer_through_windows: OfferThroughWindows<'a>,
    pub cancel: &'a CancelToken,
}

pub(super) const ONLY_OF_THE_SYSTEM: &str = "Deepwash runs as root, so the list holds only what a package manager installed for the whole system. Start Deepwash from the account of a person to see their own applications";

fn has_nothing_for_root(tools: &OwnerTools) -> bool {
    cfg!(target_os = "macos") && tools.acts_as_root()
}

pub(super) fn look_at_this_computer<Answer>(
    dirs: &Dirs,
    walker: &Walker,
    tools: &OwnerTools,
    (cancel, times): (&CancelToken, &Times),
    act: impl FnOnce(&Installed, Result<&Computer, String>) -> Answer,
) -> Answer {
    if has_nothing_for_root(tools) {
        return act(&Installed::default(), Err(ONLY_OF_THE_SYSTEM.into()));
    }
    let installed = list_installed_and_tell(dirs, cancel, times);
    let gate = match Gate::new(dirs, &config::load(dirs)) {
        Ok(gate) => gate,
        Err(error) => return act(&installed, Err(error.to_string())),
    };
    let search = match Search::new(&installed, dirs) {
        Ok(search) => search,
        Err(problem) => {
            let place = clean_text(problem.path.as_os_str());
            return act(&installed, Err(format!("'{place}': {}", problem.why)));
        }
    };
    let programs = read_other_programs();
    let computer = Computer {
        system: System::CURRENT,
        home: &dirs.home,
        installed: &installed,
        search: &search,
        gate: &gate,
        walker,
        tools,
        programs: programs.as_ref(),
        list_files: &|source, packages| list_files(source, packages, cancel),
        offer_through_windows: &|application| tools.offer_through_windows(application),
        cancel,
    };
    act(&installed, Ok(&computer))
}

fn list_files(
    source: Source,
    packages: &[&str],
    cancel: &CancelToken,
) -> Result<Vec<PathBuf>, String> {
    let question = match source {
        Source::Apt => &DEBIAN_FILES,
        Source::Dnf | Source::Zypper => &RPM_FILES,
        Source::Pacman => &PACMAN_FILES,
        _ => return Ok(Vec::new()),
    };
    let packages: HashSet<&OsStr> = packages.iter().map(OsStr::new).collect();
    let packages: Vec<&OsStr> = packages.into_iter().collect();
    let answer = ask(question, &packages, cancel).map_err(|error| error.to_string())?;
    Ok(read_files(&answer))
}

pub(super) fn read_files(answer: &[u8]) -> Vec<PathBuf> {
    let text = String::from_utf8_lossy(answer);
    let paths = text.lines().filter(|line| line.starts_with('/'));
    paths.map(PathBuf::from).collect()
}
