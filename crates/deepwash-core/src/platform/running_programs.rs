use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind, get_current_pid};

use super::system::normalize_for_comparison;
use crate::sanitize::clean_text;

pub(crate) struct RunningPrograms {
    own_id: u32,
    programs: Vec<RunningProgram>,
}

struct RunningProgram {
    id: u32,
    parent_id: Option<u32>,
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
            .map(|(id, process)| RunningProgram {
                id: id.as_u32(),
                parent_id: process.parent().map(Pid::as_u32),
                name: clean_text(process.name()),
                normalized_places: [process.cwd(), process.exe()]
                    .into_iter()
                    .flatten()
                    .map(normalize_for_comparison)
                    .collect(),
            })
            .collect();
        Some(Self {
            own_id: own_id.as_u32(),
            programs,
        })
    }

    pub fn leave_out_children(&mut self, children: &HashSet<u32>) {
        let parents: HashMap<u32, Option<u32>> = self
            .programs
            .iter()
            .map(|program| (program.id, program.parent_id))
            .collect();
        let own_id = self.own_id;
        self.programs
            .retain(|program| !is_started_by_us(program, children, own_id, &parents));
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

fn is_started_by_us(
    program: &RunningProgram,
    children: &HashSet<u32>,
    own_id: u32,
    parents: &HashMap<u32, Option<u32>>,
) -> bool {
    let mut id = program.id;
    let mut parent_id = program.parent_id;
    for _ in 0..=parents.len() {
        let Some(next_id) = parent_id else {
            return false;
        };
        if next_id == own_id {
            return children.contains(&id);
        }
        let Some(next_parent_id) = parents.get(&next_id) else {
            return children.contains(&next_id);
        };
        id = next_id;
        parent_id = *next_parent_id;
    }
    false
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
