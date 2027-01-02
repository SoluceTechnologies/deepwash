use std::time::Duration;

use deepwash_core::metrics::{
    Battery, BatteryState, DiskUse, Fan, Graphics, Memory, Missing, NetworkRates, Part, Percent,
    Processor, ProgramUse, Rate, RecentLoad, Sensors, Snapshot, Temperature, judge_health,
};

use super::explorations::{GB, MB};
use super::person::Person;
use super::plans::tell_opening;
use crate::commands::Sample;
use crate::tui::message::{Message, Screen};

fn rate(bytes_per_second: u64) -> Option<Rate> {
    Some(Rate { bytes_per_second })
}

fn disk(place: &str, total: u64, free: u64) -> DiskUse {
    DiskUse {
        place: place.into(),
        total: Some(total),
        free: Some(free),
        is_remote: false,
        read: rate(1_200_000),
        written: rate(54_400_000),
    }
}

fn program(name: &str, count: u32, share: f64, memory: u64) -> ProgramUse {
    ProgramUse {
        name: name.into(),
        count,
        processor: Percent::new(share),
        memory,
    }
}

pub fn miss(what: Part, why: &str, is_failure: bool) -> Missing {
    Missing {
        what,
        why: why.into(),
        is_failure,
    }
}

pub fn describe_laptop() -> Snapshot {
    let cores = [14.0, 6.0, 41.0, 87.0, 12.0, 9.0, 30.0, 4.0];
    let names = [
        "browser", "editor", "music", "mail", "terminal", "compiler", "calendar", "photos",
        "notes", "chat", "maps", "backup",
    ];
    let programs = names.iter().zip(1_u32..).map(|(name, place)| {
        let share = 24.0 / f64::from(place * place);
        program(name, 13 - place, share, 4_100 * MB / u64::from(place))
    });
    Snapshot {
        at: tell_opening(),
        uptime: Some(Duration::from_secs(352_398)),
        processor: Processor {
            total: Percent::new(23.4),
            cores: cores.into_iter().filter_map(Percent::new).collect(),
            load: Some([1.18, 2.82, 4.07]),
            name: Some("Made-up Processor 7 with 8 cores".into()),
        },
        memory: Memory {
            total: Some(32 * GB),
            used: Some(18 * GB),
            available: Some(12_400 * MB),
            swap_total: Some(8 * GB),
            swap_used: Some(1_200 * MB),
        },
        disks: vec![
            disk("/", 500 * GB, 150 * GB),
            disk("/home/zoe/Videos", 2_000 * GB, 900 * GB),
        ],
        network: rate(1_200_000)
            .zip(rate(90_000))
            .map(|(received, sent)| NetworkRates { received, sent }),
        graphics: vec![Graphics {
            name: "made-up card".into(),
            busy: Percent::new(12.0),
            memory_total: Some(8 * GB),
            memory_used: Some(1_200 * MB),
        }],
        sensors: Sensors {
            temperatures: vec![
                Temperature {
                    name: "processor".into(),
                    celsius: 62.0,
                    critical: Some(100.0),
                },
                Temperature {
                    name: "disk".into(),
                    celsius: 44.0,
                    critical: Some(85.0),
                },
            ],
            fans: [2_400, 2_390]
                .map(|turns_per_minute| Fan {
                    name: "fan".into(),
                    turns_per_minute,
                })
                .into(),
        },
        battery: Some(Battery {
            charge: Percent::new(81.0),
            state: Some(BatteryState::Discharging),
            capacity_left: Percent::new(92.0),
            has_unread_cell: false,
        }),
        programs: Some(programs.collect()),
        missing: Vec::new(),
        is_complete: true,
    }
}

pub fn describe_first_second() -> Snapshot {
    let mut snapshot = describe_laptop();
    snapshot.processor.total = None;
    snapshot.processor.cores.clear();
    snapshot.network = None;
    for disk in &mut snapshot.disks {
        (disk.read, disk.written) = (None, None);
    }
    for program in snapshot.programs.iter_mut().flatten() {
        program.processor = None;
    }
    snapshot.missing = vec![miss(Part::Rates, "This is the first sample", true)];
    snapshot
}

pub fn describe_computer_that_tells_little() -> Snapshot {
    let mut snapshot = describe_laptop();
    snapshot.processor.load = None;
    snapshot.memory.swap_used = None;
    snapshot.graphics.clear();
    snapshot.sensors = Sensors::default();
    snapshot.battery = None;
    for disk in &mut snapshot.disks {
        (disk.read, disk.written) = (None, None);
    }
    snapshot.missing = vec![
        miss(Part::Load, "This system gives no load average", true),
        miss(Part::Swap, "Deepwash cannot read the page file", true),
        miss(Part::DiskActivity, "Deepwash cannot read it here", true),
        miss(Part::Graphics, "Deepwash cannot read it here", true),
        miss(Part::Temperatures, "Deepwash does not ask for them", true),
        miss(Part::Fans, "Deepwash cannot read them here", true),
    ];
    snapshot
}

pub fn describe_full_computer() -> Snapshot {
    let mut snapshot = describe_laptop();
    snapshot.disks[1].free = Some(700 * MB);
    snapshot.disks[0].free = Some(40 * GB);
    snapshot.memory.available = Some(4 * GB);
    snapshot.sensors.temperatures[0].celsius = 104.0;
    let mut server = disk("/srv/office", 0, 0);
    (server.total, server.free) = (None, None);
    (server.read, server.written) = (None, None);
    server.is_remote = true;
    snapshot.disks.push(server);
    snapshot
}

pub fn judge(snapshot: Snapshot) -> Sample {
    let mut recent = RecentLoad::default();
    recent.note(&snapshot);
    Sample {
        health: judge_health(&snapshot, &recent),
        snapshot,
    }
}

pub fn see_state(snapshot: Snapshot) -> Person {
    see_state_as(Person::open(Screen::Status), snapshot)
}

pub fn see_state_as(mut person: Person, snapshot: Snapshot) -> Person {
    person.app.update(Message::Sampled(judge(snapshot)));
    person
}
