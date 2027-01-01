use std::env;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

use super::local_paths::LocalPaths;
use super::machine::Machine;
use super::{Installed, linux, macos, windows};
use crate::exec::ask;
use crate::model::CancelToken;
use crate::platform::{Dirs, Mounts, resolve_path};
use crate::safety::System;

const LONGEST_QUESTION: Duration = Duration::from_secs(60);
const ROOT: &str = "/";
const SHELL: &str = "SHELL";

pub(super) type List<'a> = &'a (dyn Fn() -> Installed + Sync);

pub fn list_installed(dirs: &Dirs, cancel: &CancelToken) -> Installed {
    let mounts = match Mounts::load() {
        Ok(mounts) => mounts,
        Err(error) => {
            let why = format!("The list of mounted disks cannot be read: {error}");
            return Installed::failed(None, why);
        }
    };
    let own_program = env::current_exe().and_then(|program| resolve_path(&program));
    let own_program = own_program.ok();
    let shell = env::var_os(SHELL).map(PathBuf::from);
    let machine = Machine {
        root: Path::new(ROOT),
        home: &dirs.home,
        own_program: own_program.as_deref(),
        shell: shell.as_deref().filter(|shell| shell.is_absolute()),
        local: LocalPaths::new(mounts),
        ask: &|question, files| ask(question, files, LONGEST_QUESTION, cancel),
    };
    let mut installed = match System::CURRENT {
        System::Linux => linux::list(&machine),
        System::MacOs => macos::list(&machine),
        System::Windows => windows::list(own_program.as_deref()),
    };
    if cancel.is_cancelled() {
        installed.add_problem(None, "The search was cancelled");
    }
    installed
}

pub(super) fn gather(lists: &[List]) -> Installed {
    let mut all = Installed::default();
    thread::scope(|scope| {
        let searches: Vec<_> = lists.iter().map(|list| scope.spawn(list)).collect();
        for search in searches {
            all.merge(search.join().unwrap_or_else(|_| {
                let why =
                    "A part of the search stopped. This is a defect in Deepwash, please report it";
                Installed::failed(None, why)
            }));
        }
    });
    all
}

#[cfg(test)]
mod tests;
