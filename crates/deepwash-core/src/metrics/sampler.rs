use std::time::{Duration, Instant};

use sysinfo::System;

use super::disks::DiskReader;
use super::kept::Kept;
use super::memory::read_memory;
use super::network::NetworkReader;
use super::processor::read_processor;
use super::programs::ProgramReader;
use super::rates::{Moment, Pace};
use super::snapshot::{Battery, Missing, Part, Sensors, Snapshot};
use crate::model::CancelToken;
use crate::platform::{SensorReader, read_battery, read_graphics};

const SENSORS_LIFETIME: Duration = Duration::from_secs(5);

type ReadPart = fn(&mut Sampler, &mut Snapshot, Option<Duration>);

const PARTS_WITH_COUNTERS_FIRST: [ReadPart; 6] = [
    |sampler, snapshot, gap| {
        snapshot.processor = read_processor(&mut sampler.system, gap, &mut snapshot.missing);
    },
    |sampler, snapshot, gap| {
        snapshot.network = sampler.network.read(gap, &mut snapshot.missing);
    },
    |sampler, snapshot, gap| {
        snapshot.disks = sampler.disks.read(gap, &mut snapshot.missing);
    },
    |sampler, snapshot, gap| {
        let missing = &mut snapshot.missing;
        snapshot.programs = sampler.programs.read(&mut sampler.system, gap, missing);
    },
    |sampler, snapshot, _| {
        snapshot.memory = read_memory(&mut sampler.system, &mut snapshot.missing);
        snapshot.uptime = read_uptime(&mut snapshot.missing);
    },
    |sampler, snapshot, _| {
        snapshot.graphics = read_graphics(&mut snapshot.missing);
        snapshot.battery = read_battery(&mut snapshot.missing);
        explain_battery(snapshot.battery.as_ref(), &mut snapshot.missing);
        let reader = &mut sampler.sensors;
        let read = |missing: &mut Vec<Missing>| reader.read(missing);
        let kept = &mut sampler.kept_sensors;
        snapshot.sensors = kept.read(Instant::now(), &mut snapshot.missing, read);
    },
];

pub struct Sampler {
    pace: Pace,
    system: System,
    network: NetworkReader,
    disks: DiskReader,
    programs: ProgramReader,
    sensors: SensorReader,
    kept_sensors: Kept<Sensors>,
}

impl Sampler {
    pub fn new(interval: Duration) -> Self {
        Self {
            pace: Pace::new(interval),
            system: System::new(),
            network: NetworkReader::default(),
            disks: DiskReader::default(),
            programs: ProgramReader::default(),
            sensors: Default::default(),
            kept_sensors: Kept::new(SENSORS_LIFETIME),
        }
    }

    pub fn sample(&mut self, cancel: &CancelToken) -> Snapshot {
        let now = Moment::now();
        let mut snapshot = Snapshot::start_at(now.clock);
        let gap = self.pace.advance(now);
        if let Err(no_rate) = gap {
            let missing = Missing::new(Part::Rates, no_rate.explain());
            snapshot.missing.push(missing);
        }
        for read_part in PARTS_WITH_COUNTERS_FIRST {
            if cancel.is_cancelled() {
                self.pace.forget();
                break;
            }
            read_part(self, &mut snapshot, gap.ok());
        }
        snapshot
    }
}

fn read_uptime(missing: &mut Vec<Missing>) -> Option<Duration> {
    let seconds = System::uptime();
    if seconds == 0 {
        let why = "The system does not tell when it started";
        missing.push(Missing::new(Part::Uptime, why));
        return None;
    }
    Some(Duration::from_secs(seconds))
}

fn explain_battery(battery: Option<&Battery>, missing: &mut Vec<Missing>) {
    let Some(battery) = battery else {
        return;
    };
    for (is_missing, what) in [
        (battery.charge.is_none(), "its charge"),
        (battery.state.is_none(), "whether it is charging"),
        (battery.capacity_left.is_none(), "how worn it is"),
    ] {
        if is_missing {
            let why = format!("The battery does not tell {what}");
            missing.push(Missing::new(Part::Battery, why));
        }
    }
}
