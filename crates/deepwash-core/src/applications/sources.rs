use std::env;
use std::thread;

use super::local_paths::LocalPaths;
use super::machine::Machine;
use super::times::Times;
use super::{Installed, TimeSpent, linux, macos, windows};
use crate::exec::ask;
use crate::model::CancelToken;
use crate::platform::{Dirs, Mounts, read_login_shells, resolve_path};
use crate::safety::{Reach, System};

const NOT_IN_THE_SANDBOX: &str =
    "DEEPWASH_SANDBOX is set, so neither the registry nor the Store is read";

pub(super) type List<'a> = (&'static str, &'a (dyn Fn() -> Installed + Sync));

pub fn list_installed(dirs: &Dirs, cancel: &CancelToken) -> Installed {
    list_installed_with_times(dirs, cancel).0
}

pub(crate) fn list_installed_and_tell(
    dirs: &Dirs,
    cancel: &CancelToken,
    times: &Times,
) -> Installed {
    list(dirs, cancel, times)
}

pub fn list_installed_with_times(dirs: &Dirs, cancel: &CancelToken) -> (Installed, Vec<TimeSpent>) {
    let times = Times::default();
    let installed = list(dirs, cancel, &times);
    (installed, times.take())
}

fn list(dirs: &Dirs, cancel: &CancelToken, times: &Times) -> Installed {
    let mounts = match Mounts::load() {
        Ok(mounts) => mounts,
        Err(error) => {
            let why = format!("The list of mounted disks cannot be read: {error}");
            return Installed::failed(None, why);
        }
    };
    let own_program = env::current_exe().and_then(|program| resolve_path(&program));
    let own_program = own_program.ok();
    let reach = Reach::of_this_run();
    if reach.has_a_sandbox() && cfg!(windows) {
        return Installed::failed(None, NOT_IN_THE_SANDBOX);
    }
    let shells = if reach.has_a_sandbox() {
        Some(Vec::new())
    } else {
        read_login_shells().ok().flatten()
    };
    let machine = Machine {
        root: &reach.root,
        home: &dirs.home,
        own_program: own_program.as_deref(),
        shells,
        local: LocalPaths::new(mounts, &dirs.home, reach.clone()),
        ask: &|question, files| {
            let what = format!("question '{}' about {} files", question.name(), files.len());
            times.measure(&what, || ask(question, files, cancel))
        },
        find_variable: &|name| env::var_os(name),
        times,
    };
    let mut installed = match System::CURRENT {
        System::Linux => linux::list(&machine),
        System::MacOs => macos::list(&machine),
        System::Windows => windows::list(own_program.as_deref(), times),
    };
    if cancel.is_cancelled() {
        installed.tell_nothing("The search was cancelled");
    }
    installed
}

pub(super) fn gather(lists: &[List], times: &Times) -> Installed {
    let mut all = Installed::default();
    thread::scope(|scope| {
        let searches: Vec<_> = lists
            .iter()
            .map(|(name, list)| scope.spawn(move || times.measure_source(name, list)))
            .collect();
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
