use std::collections::HashSet;
use std::path::{Path, PathBuf};

use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind, get_current_pid};

use super::system::normalize_for_comparison;
use crate::sanitize::clean_text;

pub(crate) struct RunningPrograms {
    programs: Vec<RunningProgram>,
}

struct RunningProgram {
    name: String,
    normalized_places: Vec<PathBuf>,
}

impl RunningPrograms {
    pub fn read() -> Option<Self> {
        let mut system = System::new();
        system.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing()
                .with_cwd(UpdateKind::Always)
                .with_exe(UpdateKind::Always)
                .without_tasks(),
        );
        let own_id = get_current_pid().ok()?;
        let own_process = system.process(own_id)?;
        own_process.cwd().or(own_process.exe())?;
        let waiting_for_us = list_with_ancestors(&system, own_id);
        let programs = system
            .processes()
            .iter()
            .filter(|(id, _)| !waiting_for_us.contains(id))
            .map(|(_, process)| RunningProgram {
                name: clean_text(process.name()),
                normalized_places: [process.cwd(), process.exe()]
                    .into_iter()
                    .flatten()
                    .map(normalize_for_comparison)
                    .collect(),
            })
            .collect();
        Some(Self { programs })
    }

    pub fn find_inside(&self, folder: &Path) -> Option<&str> {
        let folder = normalize_for_comparison(folder);
        self.programs
            .iter()
            .find(|program| {
                let mut places = program.normalized_places.iter();
                places.any(|place| place.starts_with(&folder))
            })
            .map(|program| program.name.as_str())
    }
}

fn list_with_ancestors(system: &System, id: Pid) -> HashSet<Pid> {
    let mut family = HashSet::from([id]);
    let mut youngest = system.process(id);
    while let Some(child) = youngest {
        youngest = child
            .parent()
            .and_then(|parent_id| system.process(parent_id))
            .filter(|parent| parent.start_time() <= child.start_time())
            .filter(|parent| family.insert(parent.pid()));
    }
    family
}

#[cfg(test)]
#[allow(
    clippy::disallowed_methods,
    reason = "tests start a program that waits in their own temporary folder"
)]
mod tests;
