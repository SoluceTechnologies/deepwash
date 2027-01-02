use deepwash_core::metrics::{Graphics, Part, Snapshot};

pub fn awaits_rates(snapshot: &Snapshot) -> bool {
    let mut missing = snapshot.missing.iter();
    missing.any(|missing| missing.what == Part::Rates)
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Gaps {
    pub not_available: Vec<Part>,
    pub partly_read: Vec<Part>,
}

pub fn find_gaps(snapshot: &Snapshot) -> Gaps {
    let mut gaps = Gaps::default();
    for missing in &snapshot.missing {
        let part = missing.what;
        let list = if !is_known(snapshot, part) {
            &mut gaps.not_available
        } else if missing.is_failure {
            &mut gaps.partly_read
        } else {
            continue;
        };
        if part != Part::Rates && !list.contains(&part) {
            list.push(part);
        }
    }
    gaps
}

pub fn tells_something(card: &Graphics) -> bool {
    card.busy.is_some() || card.memory_used.is_some()
}

fn is_known(snapshot: &Snapshot, part: Part) -> bool {
    let (processor, memory) = (&snapshot.processor, &snapshot.memory);
    match part {
        Part::Rates => false,
        Part::Uptime => snapshot.uptime.is_some(),
        Part::Processor => processor.total.is_some(),
        Part::ProcessorName => processor.name.is_some(),
        Part::Load => processor.load.is_some(),
        Part::Memory => memory.available.or(memory.used).is_some(),
        Part::Swap => memory.swap_used.is_some(),
        Part::Disks => !snapshot.disks.is_empty(),
        Part::DiskActivity => {
            let mut disks = snapshot.disks.iter();
            disks.any(|disk| disk.read.is_some())
        }
        Part::Network => snapshot.network.is_some(),
        Part::Graphics => snapshot.graphics.iter().any(tells_something),
        Part::Temperatures => !snapshot.sensors.temperatures.is_empty(),
        Part::Fans => !snapshot.sensors.fans.is_empty(),
        Part::Battery => snapshot.battery.is_some(),
        Part::Programs => snapshot.programs.is_some(),
    }
}
