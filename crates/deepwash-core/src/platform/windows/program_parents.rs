use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};

pub fn list_programs_with_parents() -> Vec<(u32, Option<u32>)> {
    let mut system = System::new();
    let nothing_else = ProcessRefreshKind::nothing();
    system.refresh_processes_specifics(ProcessesToUpdate::All, true, nothing_else);
    let programs = system.processes().iter();
    programs
        .map(|(id, program)| (id.as_u32(), program.parent().map(Pid::as_u32)))
        .collect()
}
