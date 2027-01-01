mod entries;

use deepwash_core::metrics::{
    Battery, BatteryState, DiskUse, Fan, Graphics, Health, Missing, Part, Penalty, Percent,
    ProgramUse, Rate, Snapshot, Temperature,
};
use deepwash_core::sanitize::escape_text;

pub use entries::StatusEntry;
use entries::{
    BatteryEntry, DiskEntry, FanEntry, GraphicsEntry, HealthEntry, MemoryEntry, MissingEntry,
    NetworkEntry, ProcessorEntry, ProgramEntry, ReasonEntry, TemperatureEntry,
};

use super::document::Document;
use super::entries::count_seconds;
use crate::commands::Sample;

pub fn describe_status_as_document(sample: &Sample) -> Document {
    Document {
        status: Some(StatusEntry::from(sample)),
        ..Document::new(Some("status"))
    }
}

impl From<&Sample> for StatusEntry {
    fn from(Sample { snapshot, health }: &Sample) -> Self {
        let network = snapshot.network;
        let programs = snapshot.programs.as_ref();
        Self {
            at: count_seconds(snapshot.at),
            complete: snapshot.is_complete,
            health: describe_health(health),
            uptime: snapshot.uptime.map(|uptime| uptime.as_secs()),
            processor: describe_processor(snapshot),
            memory: MemoryEntry {
                total: snapshot.memory.total,
                used: snapshot.memory.used,
                available: snapshot.memory.available,
                swap_total: snapshot.memory.swap_total,
                swap_used: snapshot.memory.swap_used,
            },
            disks: snapshot.disks.iter().map(describe_disk).collect(),
            network: network.map(|rates| NetworkEntry {
                received_per_second: rates.received.bytes_per_second,
                sent_per_second: rates.sent.bytes_per_second,
            }),
            graphics: snapshot.graphics.iter().map(describe_graphics).collect(),
            temperatures: list(&snapshot.sensors.temperatures, describe_temperature),
            fans: list(&snapshot.sensors.fans, describe_fan),
            battery: snapshot.battery.as_ref().map(describe_battery),
            programs: programs.map(|programs| list(programs, describe_program)),
            missing: list(&snapshot.missing, describe_missing),
        }
    }
}

fn list<Found, Entry>(found: &[Found], describe: fn(&Found) -> Entry) -> Vec<Entry> {
    found.iter().map(describe).collect()
}

fn describe_health(health: &Health) -> HealthEntry {
    let describe = |reason: &Penalty| ReasonEntry {
        part: identify(reason.part),
        points: reason.points,
        text: reason.text.clone(),
    };
    let not_checked = health.not_checked.iter().copied();
    HealthEntry {
        score: health.score,
        reasons: health.reasons.iter().map(describe).collect(),
        not_checked: not_checked.map(identify).collect(),
    }
}

fn describe_processor(snapshot: &Snapshot) -> ProcessorEntry {
    let processor = &snapshot.processor;
    ProcessorEntry {
        name: processor.name.clone(),
        percent: processor.total.map(round),
        cores: processor.cores.iter().copied().map(round).collect(),
        load: processor.load.map(|load| load.map(round_number)),
    }
}

fn describe_disk(disk: &DiskUse) -> DiskEntry {
    let count = |rate: Rate| rate.bytes_per_second;
    DiskEntry {
        id: escape_text(disk.place.as_os_str()),
        path: disk.place.to_str().map(str::to_string),
        remote: disk.is_remote,
        total: disk.total,
        free: disk.free,
        read_per_second: disk.read.map(count),
        written_per_second: disk.written.map(count),
        smart_state: None,
    }
}

fn describe_graphics(card: &Graphics) -> GraphicsEntry {
    GraphicsEntry {
        name: card.name.clone(),
        percent: card.busy.map(round),
        memory_total: card.memory_total,
        memory_used: card.memory_used,
    }
}

fn describe_temperature(sensor: &Temperature) -> TemperatureEntry {
    TemperatureEntry {
        name: sensor.name.clone(),
        celsius: sensor.celsius,
        critical: sensor.critical,
    }
}

fn describe_fan(fan: &Fan) -> FanEntry {
    FanEntry {
        name: fan.name.clone(),
        turns_per_minute: fan.turns_per_minute,
    }
}

fn describe_battery(battery: &Battery) -> BatteryEntry {
    BatteryEntry {
        charge_percent: battery.charge.map(round),
        state: battery.state.map(|state| match state {
            BatteryState::Charging => "charging",
            BatteryState::Discharging => "discharging",
            BatteryState::Full => "full",
            BatteryState::NotCharging => "not_charging",
        }),
        capacity_left_percent: battery.capacity_left.map(round),
    }
}

fn describe_program(program: &ProgramUse) -> ProgramEntry {
    ProgramEntry {
        name: program.name.clone(),
        count: program.count,
        percent: program.processor.map(round),
        memory: program.memory,
    }
}

fn describe_missing(missing: &Missing) -> MissingEntry {
    MissingEntry {
        part: identify(missing.what),
        why: missing.why.clone(),
        is_failure: missing.is_failure,
    }
}

fn round(share: Percent) -> f64 {
    round_number(share.value())
}

fn round_number(number: f64) -> f64 {
    (number * 100.0).round() / 100.0
}

fn identify(part: Part) -> &'static str {
    match part {
        Part::Rates => "rates",
        Part::Uptime => "uptime",
        Part::Processor => "processor",
        Part::ProcessorName => "processor_name",
        Part::Load => "load",
        Part::Memory => "memory",
        Part::Swap => "swap",
        Part::Disks => "disks",
        Part::DiskActivity => "disk_activity",
        Part::Network => "network",
        Part::Graphics => "graphics",
        Part::Temperatures => "temperatures",
        Part::Fans => "fans",
        Part::Battery => "battery",
        Part::Programs => "programs",
    }
}
