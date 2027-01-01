use std::cmp::Reverse;
use std::collections::HashMap;
use std::ffi::OsStr;
use std::path::Path;
use std::time::Duration;

use sysinfo::{Process, ProcessRefreshKind, ProcessesToUpdate, System, ThreadKind, UpdateKind};

use super::rates::Counters;
use super::snapshot::{Missing, Part, Percent, ProgramUse};
use crate::sanitize::clean_text;

const KERNEL: &str = "kernel";
const MILLISECONDS_PER_SECOND: f64 = 1_000.0;

pub(super) type ProgramIdentity = (u32, u64);

pub(super) struct Program {
    pub identity: ProgramIdentity,
    pub application: String,
    pub processor_milliseconds: u64,
    pub memory: u64,
}

impl Program {
    fn describe(process: &Process) -> Self {
        let application = if process.thread_kind() == Some(ThreadKind::Kernel) {
            KERNEL.into()
        } else {
            name_application(process.exe(), process.name())
        };
        Self {
            identity: (process.pid().as_u32(), process.start_time()),
            application,
            processor_milliseconds: process.accumulated_cpu_time(),
            memory: process.memory(),
        }
    }
}

#[derive(Default)]
struct Application {
    count: u32,
    processor_milliseconds_per_second: Option<f64>,
    memory: u64,
}

#[derive(Default)]
pub(super) struct ProgramReader {
    processor_times: Counters<ProgramIdentity>,
}

impl ProgramReader {
    pub fn read(
        &mut self,
        system: &mut System,
        gap: Option<Duration>,
        missing: &mut Vec<Missing>,
    ) -> Option<Vec<ProgramUse>> {
        let details = ProcessRefreshKind::nothing()
            .with_cpu()
            .with_memory()
            .with_exe(UpdateKind::OnlyIfNotSet)
            .without_tasks();
        if system.refresh_processes_specifics(ProcessesToUpdate::All, true, details) == 0 {
            *self = Self::default();
            let why = "The list of running programs cannot be read";
            missing.push(Missing::new(Part::Programs, why));
            return None;
        }
        let programs = system.processes().values().map(Program::describe).collect();
        Some(self.add_up(programs, system.cpus().len(), gap))
    }

    pub fn add_up(
        &mut self,
        mut programs: Vec<Program>,
        core_count: usize,
        gap: Option<Duration>,
    ) -> Vec<ProgramUse> {
        programs.retain(|program| program.processor_milliseconds > 0 || program.memory > 0);
        let identities = programs.iter().map(|program| &program.identity);
        self.processor_times.count_new_from_zero(identities);
        let times = programs
            .iter()
            .map(|program| (program.identity, program.processor_milliseconds));
        let rates = self.processor_times.advance(times.collect(), gap);

        let mut applications: HashMap<String, Application> = HashMap::new();
        for program in programs {
            let application = applications.entry(program.application).or_default();
            application.count += 1;
            application.memory = application.memory.saturating_add(program.memory);
            if let Some(rate) = rates.get(&program.identity).copied().flatten() {
                *application
                    .processor_milliseconds_per_second
                    .get_or_insert_default() += rate;
            }
        }
        sort_by_use(applications, core_count)
    }
}

fn sort_by_use(applications: HashMap<String, Application>, core_count: usize) -> Vec<ProgramUse> {
    let whole_processor = MILLISECONDS_PER_SECOND * core_count as f64;
    let mut programs: Vec<ProgramUse> = applications
        .into_iter()
        .map(|(name, application)| ProgramUse {
            name,
            count: application.count,
            processor: application
                .processor_milliseconds_per_second
                .and_then(|used| Percent::new(used / whole_processor * 100.0)),
            memory: application.memory,
        })
        .collect();
    programs.sort_by(|one, other| {
        let used = |program: &ProgramUse| program.processor.map_or(0.0, Percent::value);
        used(other)
            .total_cmp(&used(one))
            .then_with(|| Reverse(one.memory).cmp(&Reverse(other.memory)))
            .then_with(|| one.name.cmp(&other.name))
    });
    programs
}

pub(super) fn name_application(file: Option<&Path>, program: &OsStr) -> String {
    if let Some(bundle) = file.and_then(find_bundle) {
        return clean_text(bundle);
    }
    let name = file
        .and_then(Path::file_name)
        .filter(|name| name.to_string_lossy().contains(char::is_alphabetic))
        .unwrap_or(program);
    clean_text(leave_out_extension(name, "exe").unwrap_or(name))
}

fn find_bundle(file: &Path) -> Option<&OsStr> {
    let mut parts = file.components();
    parts.find_map(|part| leave_out_extension(part.as_os_str(), "app"))
}

fn leave_out_extension<'name>(name: &'name OsStr, extension: &str) -> Option<&'name OsStr> {
    let name = Path::new(name);
    let found = name.extension()?;
    found
        .eq_ignore_ascii_case(extension)
        .then(|| name.file_stem())?
}
