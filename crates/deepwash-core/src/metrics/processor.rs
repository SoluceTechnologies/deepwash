use std::time::Duration;

use sysinfo::{CpuRefreshKind, System};

use super::snapshot::{Missing, Part, Percent, Processor};
use crate::platform::read_load;
use crate::sanitize::clean_text;

pub(super) fn read_processor(
    system: &mut System,
    gap: Option<Duration>,
    missing: &mut Vec<Missing>,
) -> Processor {
    system.refresh_cpu_specifics(CpuRefreshKind::nothing().with_cpu_usage());
    let (total, cores) = read_use(system, gap, missing);
    let name = read_name(system);
    if name.is_none() {
        let why = "The system does not tell the name of the processor";
        missing.push(Missing::new(Part::ProcessorName, why));
    }
    let load = read_load();
    if load.is_none() {
        let why = "This system gives no load average";
        missing.push(Missing::new(Part::Load, why));
    }
    Processor {
        total,
        cores,
        load,
        name,
    }
}

fn read_use(
    system: &System,
    gap: Option<Duration>,
    missing: &mut Vec<Missing>,
) -> (Option<Percent>, Vec<Percent>) {
    if system.cpus().is_empty() {
        let why = "The use of the processor cannot be read";
        missing.push(Missing::new(Part::Processor, why));
        return (None, Vec::new());
    }
    if gap.is_none() {
        return (None, Vec::new());
    }
    let cores = system.cpus().iter();
    let cores = cores.filter_map(|core| Percent::new(core.cpu_usage().into()));
    let total = Percent::new(system.global_cpu_usage().into());
    (total, cores.collect())
}

fn read_name(system: &System) -> Option<String> {
    let name = system.cpus().first()?.brand().trim();
    (!name.is_empty()).then(|| clean_text(name.as_ref()))
}
