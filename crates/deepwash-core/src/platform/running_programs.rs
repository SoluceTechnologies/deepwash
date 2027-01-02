use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind, get_current_pid};

#[cfg(target_os = "linux")]
use super::linux::ProgramMounts;
use super::system::{normalize_for_comparison, resolve_path};
use names::ProgramNames;
use places::{Places, list_places, resolve_once};
#[cfg(not(target_os = "linux"))]
use without_mounts::ProgramMounts;

mod names;
mod places;
#[cfg(not(target_os = "linux"))]
mod without_mounts;

pub(crate) struct RunningPrograms {
    own_id: u32,
    own_start_time: u64,
    programs: Vec<RunningProgram>,
    programs_that_wait_for_us: Vec<RunningProgram>,
    mounts: ProgramMounts,
}

struct RunningProgram {
    id: u32,
    parent_id: Option<u32>,
    start_time: u64,
    names: ProgramNames,
    working_folder: Places,
    file: Places,
}

pub(crate) struct WaitingProgram<'run> {
    pub name: &'run str,
    pub works_there: bool,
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
        let mut known_paths = HashMap::new();
        let mut resolve = |path: &Path| {
            if !cfg!(windows) {
                return None;
            }
            resolve_once(&mut known_paths, path, |path| resolve_path(path).ok())
        };
        let mut mounts = ProgramMounts::read();
        let processes = system.processes().iter();
        let (programs_that_wait_for_us, programs) = processes
            .map(|(id, process)| {
                let mut locate = |path: Option<&Path>| Places {
                    normalized: list_places(path, &mut resolve),
                    on_device: path.and_then(|path| mounts.locate_for(id.as_u32(), path)),
                };
                let working_folder = locate(process.cwd());
                let mut file = locate(process.exe());
                let real_file = find_real_file(id.as_u32());
                let real_file = real_file.as_deref().map(normalize_for_comparison);
                file.normalized.extend(real_file);
                RunningProgram {
                    id: id.as_u32(),
                    parent_id: process.parent().map(Pid::as_u32),
                    start_time: process.start_time(),
                    names: ProgramNames::read(process.name(), process.exe()),
                    working_folder,
                    file,
                }
            })
            .partition(|program| waiting_for_us.contains(&Pid::from_u32(program.id)));
        Some(Self {
            own_id: own_id.as_u32(),
            own_start_time: own_process.start_time(),
            programs,
            programs_that_wait_for_us,
            mounts,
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
        let wanted = self.locate(folder);
        let mut programs = self.programs.iter();
        let program = programs
            .find(|program| wanted.hold(&program.working_folder) || wanted.hold(&program.file))?;
        Some(program.names.shown())
    }

    pub fn find_waiting_inside(&self, folder: &Path) -> Option<WaitingProgram<'_>> {
        let wanted = self.locate(folder);
        let waiting = || self.programs_that_wait_for_us.iter();
        let works_there = waiting().find(|program| wanted.hold(&program.working_folder));
        let program = works_there.or_else(|| waiting().find(|program| wanted.hold(&program.file)));
        Some(WaitingProgram {
            name: program?.names.shown(),
            works_there: works_there.is_some(),
        })
    }

    fn locate(&self, folder: &Path) -> Places {
        Places {
            normalized: vec![normalize_for_comparison(folder)],
            on_device: self.mounts.locate(folder),
        }
    }

    pub fn find_started_from(&self, is_its_file: impl Fn(&Path) -> bool) -> Option<&str> {
        let is_found = |places: &Places| places.normalized.iter().any(|place| is_its_file(place));
        let others = self.programs.iter();
        let mut others = others.filter(|one| is_found(&one.working_folder) || is_found(&one.file));
        let waiting = || self.programs_that_wait_for_us.iter();
        let started = others.next();
        let started = started.or_else(|| waiting().find(|program| is_found(&program.file)));
        started.map(|program| program.names.shown())
    }

    pub fn find_named(&self, wanted: &[String]) -> Option<&str> {
        let mut programs = self.programs.iter().chain(&self.programs_that_wait_for_us);
        programs.find_map(|program| program.names.find_one_of(wanted))
    }
}

#[cfg(target_os = "macos")]
fn find_real_file(process_id: u32) -> Option<PathBuf> {
    super::macos::find_program_file(process_id)
}

#[cfg(not(target_os = "macos"))]
fn find_real_file(_process_id: u32) -> Option<PathBuf> {
    None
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
pub(crate) mod tests;
