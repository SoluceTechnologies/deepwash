use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};

use crate::platform::installed_programs::RunningProgram;

pub fn list_running_programs() -> Vec<RunningProgram> {
    let mut system = System::new();
    let nothing_else = ProcessRefreshKind::nothing();
    system.refresh_processes_specifics(ProcessesToUpdate::All, true, nothing_else);
    let programs = system.processes().iter();
    programs
        .map(|(id, program)| RunningProgram {
            id: id.as_u32(),
            parent: program.parent().map(Pid::as_u32),
            started: program.start_time(),
        })
        .collect()
}
