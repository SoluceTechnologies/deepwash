use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind, get_current_pid};

use super::system::{normalize_for_comparison, resolve_path};
use crate::sanitize::clean_text;

pub(crate) struct RunningPrograms {
    own_id: u32,
    own_start_time: u64,
    programs: Vec<RunningProgram>,
}

struct RunningProgram {
    id: u32,
    parent_id: Option<u32>,
    start_time: u64,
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
        let mut real_paths = HashMap::new();
        let mut resolve_once = |path: &Path| {
            if !cfg!(windows) {
                return None;
            }
            let real_path = real_paths
                .entry(path.to_path_buf())
                .or_insert_with(|| resolve_path(path).ok());
            real_path.clone()
        };
        let programs = system
            .processes()
            .iter()
            .filter(|(id, _)| !waiting_for_us.contains(id))
            .map(|(id, process)| RunningProgram {
                id: id.as_u32(),
                parent_id: process.parent().map(Pid::as_u32),
                start_time: process.start_time(),
                name: clean_text(process.name()),
                normalized_places: list_places(process.cwd(), process.exe(), &mut resolve_once),
            })
            .collect();
        Some(Self {
            own_id: own_id.as_u32(),
            own_start_time: own_process.start_time(),
            programs,
        })
    }

    pub fn leave_out_children(&mut self, children: &HashSet<u32>) {
        let programs_by_id: HashMap<u32, &RunningProgram> = self
            .programs
            .iter()
            .map(|program| (program.id, program))
            .collect();
        let started_by_us: HashSet<u32> = self
            .programs
            .iter()
            .filter(|program| self.has_started(program, children, &programs_by_id))
            .map(|program| program.id)
            .collect();
        self.programs
            .retain(|program| !started_by_us.contains(&program.id));
    }

    fn has_started(
        &self,
        program: &RunningProgram,
        children: &HashSet<u32>,
        programs_by_id: &HashMap<u32, &RunningProgram>,
    ) -> bool {
        let mut oldest = program;
        for _ in 0..=programs_by_id.len() {
            let Some(parent_id) = oldest.parent_id else {
                return false;
            };
            let is_as_recent_as_us = oldest.start_time >= self.own_start_time;
            if parent_id == self.own_id {
                return is_as_recent_as_us && children.contains(&oldest.id);
            }
            let Some(parent) = programs_by_id.get(&parent_id) else {
                return is_as_recent_as_us && children.contains(&parent_id);
            };
            if parent.start_time > oldest.start_time {
                return false;
            }
            oldest = parent;
        }
        false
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

fn list_places(
    working_folder: Option<&Path>,
    file: Option<&Path>,
    resolve: &mut impl FnMut(&Path) -> Option<PathBuf>,
) -> Vec<PathBuf> {
    let mut places = Vec::new();
    for given in [working_folder, file].into_iter().flatten() {
        places.push(normalize_for_comparison(given));
        if is_on_a_server(given) {
            continue;
        }
        if let Some(real) = resolve(given) {
            places.push(normalize_for_comparison(&real));
        }
    }
    places
}

fn is_on_a_server(path: &Path) -> bool {
    let spelling = path.to_string_lossy().replace('/', r"\").to_lowercase();
    let is_verbatim_and_local = spelling.starts_with(r"\\?\") && !spelling.starts_with(r"\\?\unc\");
    spelling.starts_with(r"\\") && !is_verbatim_and_local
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
