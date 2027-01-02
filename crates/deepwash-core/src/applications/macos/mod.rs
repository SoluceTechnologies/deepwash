mod agents;
mod binary_list;
mod bundles;
mod casks;
mod information;
mod last_use;
mod nested;

pub(crate) use self::agents::{
    find_agents, find_agents_without_their_program, list_labels, read_agent,
};
pub(crate) use self::information::find_main_program;
use super::machine::Machine;
use super::{Installed, TraceKind};
use crate::safety::System;

pub(super) fn list(machine: &Machine) -> Installed {
    let times = machine.times;
    let mut installed = times.measure_source("bundles", || bundles::list(machine));
    times.measure("casks", || casks::name_casks(machine, &mut installed));
    let mut installed = installed.tell_when_whole(TraceKind::BundleIdentifier);
    times.measure("last uses", || {
        last_use::add_last_uses(machine, &mut installed.applications);
    });
    installed.finish(System::MacOs, machine.own_program)
}

#[cfg(all(test, unix))]
mod tests;
