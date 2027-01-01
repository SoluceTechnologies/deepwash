use std::path::Path;
use std::thread;
use std::time::Duration;

use super::local_paths::LocalPaths;
use super::machine::Machine;
use super::{Installed, linux, macos, windows};
use crate::exec::ask;
use crate::model::CancelToken;
use crate::platform::{Dirs, Mounts};
use crate::safety::System;

const LONGEST_QUESTION: Duration = Duration::from_secs(60);
const ROOT: &str = "/";

pub(super) type List<'a> = &'a (dyn Fn() -> Installed + Sync);

pub fn list_installed(dirs: &Dirs, cancel: &CancelToken) -> Installed {
    let mounts = match Mounts::load() {
        Ok(mounts) => mounts,
        Err(error) => {
            let why = format!("The list of mounted disks cannot be read: {error}");
            return Installed::failed(None, why);
        }
    };
    let machine = Machine {
        root: Path::new(ROOT),
        home: &dirs.home,
        local: LocalPaths::new(mounts),
        ask: &|question, files| ask(question, files, LONGEST_QUESTION, cancel),
    };
    let mut installed = match System::CURRENT {
        System::Linux => linux::list(&machine),
        System::MacOs => macos::list(&machine),
        System::Windows => windows::list(),
    };
    if cancel.is_cancelled() {
        installed.add_problem(None, "The search was cancelled");
    }
    installed.sort();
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
