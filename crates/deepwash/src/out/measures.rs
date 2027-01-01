use deepwash_core::metrics::{
    Battery, BatteryState, DiskUse, Graphics, Memory, Part, Penalty, Percent, Processor, Snapshot,
    Temperature,
};
use deepwash_core::model::Size;
use deepwash_core::sanitize::clean_text;
use deepwash_core::units::format_size;

use super::gaps::{awaits_rates, tells_something};
use super::words::{say_count, say_rate, write_count};
use crate::commands::Sample;
use crate::exit::NOT_AVAILABLE;

const AWAITED: &str = "with the next sample";
const NOT_ASKED: &str = "on a server, not asked";

#[derive(Debug, Clone, PartialEq)]
pub enum Reading {
    Share(Percent),
    Value(String),
    Awaited,
    NotAvailable,
    NotAsked,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Measure {
    pub part: Part,
    pub label: String,
    pub reading: Reading,
    pub facts: Vec<String>,
    pub points: Option<u8>,
}

impl Reading {
    fn of_rate(share: Option<Percent>, snapshot: &Snapshot) -> Self {
        share.map_or_else(|| Self::explain_gap(snapshot), Self::Share)
    }

    fn explain_gap(snapshot: &Snapshot) -> Self {
        if awaits_rates(snapshot) {
            Self::Awaited
        } else {
            Self::NotAvailable
        }
    }

    pub fn write(&self) -> String {
        match self {
            Self::Share(share) => say_percent(*share),
            Self::Value(value) => value.clone(),
            Self::Awaited => AWAITED.into(),
            Self::NotAvailable => NOT_AVAILABLE.into(),
            Self::NotAsked => NOT_ASKED.into(),
        }
    }
}

impl Measure {
    fn new(part: Part, label: impl Into<String>, reading: Reading) -> Self {
        Self {
            part,
            label: label.into(),
            reading,
            facts: Vec::new(),
            points: None,
        }
    }

    fn with_facts(self, facts: impl IntoIterator<Item = Option<String>>) -> Self {
        let facts = facts.into_iter().flatten().collect();
        Self { facts, ..self }
    }

    fn take_points(mut self, reasons: &[Penalty]) -> Self {
        let mut reasons = reasons.iter();
        let costs = |reason: &&Penalty| {
            let is_one_of_many = self.part == Part::Disks;
            let is_named = reason.subject.as_ref() == Some(&self.label);
            reason.part == self.part && (is_named || !is_one_of_many)
        };
        self.points = reasons.find(costs).map(|reason| reason.points);
        self
    }
}

pub fn say_percent(share: Percent) -> String {
    let share = share.value();
    if share > 0.0 && share < 1.0 {
        return "<1 %".into();
    }
    format!("{share:.0} %")
}

pub fn say_points(points: u8) -> String {
    format!("costs {}", say_count(points.into(), "point"))
}

pub fn list_measures(sample: &Sample) -> Vec<Measure> {
    let snapshot = &sample.snapshot;
    let mut measures = vec![describe_processor(&snapshot.processor, snapshot)];
    let cards = snapshot.graphics.iter();
    let cards = cards.filter(|card| tells_something(card));
    measures.extend(cards.map(describe_graphics));
    measures.push(describe_memory(&snapshot.memory));
    measures.extend(describe_swap(&snapshot.memory));
    measures.extend(snapshot.disks.iter().map(describe_disk));
    if snapshot.disks.is_empty() {
        let unknown = Reading::NotAvailable;
        measures.push(Measure::new(Part::Disks, "Disks", unknown));
    }
    measures.extend(describe_network(snapshot));
    measures.extend(describe_sensors(snapshot));
    measures.extend(snapshot.battery.as_ref().map(describe_battery));
    let reasons = &sample.health.reasons;
    let measures = measures.into_iter();
    measures
        .map(|measure| measure.take_points(reasons))
        .collect()
}

fn describe_processor(processor: &Processor, snapshot: &Snapshot) -> Measure {
    let busiest = processor.cores.iter().copied();
    let busiest = busiest.max_by(|one, other| one.value().total_cmp(&other.value()));
    let cores = busiest.map(|busiest| {
        let count = say_count(processor.cores.len(), "core");
        format!("{count}, the busiest at {}", say_percent(busiest))
    });
    let load = processor
        .load
        .map(|[minute, five, fifteen]| format!("load {minute:.2}, {five:.2}, {fifteen:.2}"));
    let reading = Reading::of_rate(processor.total, snapshot);
    Measure::new(Part::Processor, "In use", reading).with_facts([cores, load])
}

fn describe_graphics(card: &Graphics) -> Measure {
    let reading = card.busy.map_or(Reading::NotAvailable, Reading::Share);
    let name = clean_text(card.name.as_ref());
    let memory = card.memory_used.zip(card.memory_total);
    let memory = memory.map(|(used, total)| say_part(used, total, "used"));
    Measure::new(Part::Graphics, "Graphics", reading).with_facts([Some(name), memory])
}

fn describe_memory(memory: &Memory) -> Measure {
    let available = memory.available.zip(memory.total);
    let reading = match (available, memory.used) {
        (Some((available, total)), _) => find_used_share(available, total),
        (None, Some(used)) => memory.total.and_then(|total| Percent::of(used, total)),
        (None, None) => None,
    };
    let available = available.map(|(part, total)| say_part(part, total, "available"));
    let used = memory.used.zip(memory.total);
    let used = used.map(|(part, total)| say_part(part, total, "used"));
    let reading = reading.map_or(Reading::NotAvailable, Reading::Share);
    Measure::new(Part::Memory, "In use", reading).with_facts([available.or(used)])
}

fn describe_swap(memory: &Memory) -> Option<Measure> {
    let (used, total) = memory.swap_used.zip(memory.swap_total)?;
    let share = Percent::of(used, total).filter(|_| total > 0)?;
    let swap = Measure::new(Part::Swap, "Swap", Reading::Share(share));
    Some(swap.with_facts([Some(say_part(used, total, "used"))]))
}

fn describe_disk(disk: &DiskUse) -> Measure {
    let place = clean_text(disk.place.as_os_str());
    if disk.is_remote {
        return Measure::new(Part::Disks, place, Reading::NotAsked);
    }
    let space = disk.free.zip(disk.total);
    let used = space.and_then(|(free, total)| find_used_share(free, total));
    let space = space.map(|(free, total)| say_part(free, total, "free"));
    let activity = disk.read.zip(disk.written).map(|(read, written)| {
        let (read, written) = (say_rate(read), say_rate(written));
        format!("read {read}, written {written}")
    });
    let reading = used.map_or(Reading::NotAvailable, Reading::Share);
    Measure::new(Part::Disks, place, reading).with_facts([space, activity])
}

fn describe_network(snapshot: &Snapshot) -> Vec<Measure> {
    let Some(rates) = snapshot.network else {
        let gap = Reading::explain_gap(snapshot);
        return vec![Measure::new(Part::Network, "Received and sent", gap)];
    };
    [("Received", rates.received), ("Sent", rates.sent)]
        .map(|(label, rate)| {
            let rate = Reading::Value(say_rate(rate));
            Measure::new(Part::Network, label, rate)
        })
        .into()
}

fn describe_sensors(snapshot: &Snapshot) -> Vec<Measure> {
    let sensors = &snapshot.sensors;
    let hottest = find_hottest(&sensors.temperatures).map(|sensor| {
        let name = clean_text(sensor.name.as_ref());
        let limit = sensor.critical.map(say_degrees);
        let limit = limit.map(|limit| format!("its limit is {limit}"));
        let degrees = Reading::Value(say_degrees(sensor.celsius));
        Measure::new(Part::Temperatures, "Hottest", degrees).with_facts([Some(name), limit])
    });
    let turns = sensors.fans.iter().map(|fan| fan.turns_per_minute).max();
    let fans = turns.map(|turns| {
        let count = sensors.fans.len();
        let others = (count > 1).then(|| format!("the fastest of {count}"));
        let turns = Reading::Value(format!("{} a minute", write_count(turns, "turn")));
        let label = if count > 1 { "Fans" } else { "Fan" };
        Measure::new(Part::Fans, label, turns).with_facts([others])
    });
    hottest.into_iter().chain(fans).collect()
}

pub fn find_hottest(temperatures: &[Temperature]) -> Option<&Temperature> {
    let excess = |sensor: &Temperature| Some(sensor.celsius - sensor.critical?);
    let above = temperatures.iter().filter_map(|sensor| {
        let excess = excess(sensor).filter(|excess| *excess > 0.0)?;
        Some((sensor, excess))
    });
    let above = above.max_by(|(_, one), (_, other)| one.total_cmp(other));
    let sensors = temperatures.iter();
    let hottest = sensors.max_by(|one, other| one.celsius.total_cmp(&other.celsius));
    above.map(|(sensor, _)| sensor).or(hottest)
}

fn describe_battery(battery: &Battery) -> Measure {
    let reading = battery.charge.map_or(Reading::NotAvailable, Reading::Share);
    let state = battery.state.map(|state| name_state(state).to_string());
    let left = battery.capacity_left.map(say_percent);
    let left = left.map(|left| format!("holds {left} of its first capacity"));
    Measure::new(Part::Battery, "Battery", reading).with_facts([state, left])
}

pub fn name_state(state: BatteryState) -> &'static str {
    match state {
        BatteryState::Charging => "charging",
        BatteryState::Discharging => "discharging",
        BatteryState::Full => "full",
        BatteryState::NotCharging => "not charging",
    }
}

pub fn say_degrees(celsius: f64) -> String {
    format!("{celsius:.0} degrees")
}

fn find_used_share(left: u64, total: u64) -> Option<Percent> {
    let left = Percent::of(left, total)?;
    Percent::new(100.0 - left.value().floor())
}

fn say_part(part: u64, whole: u64, state: &str) -> String {
    let [part, whole] = [part, whole].map(|bytes| format_size(Size::Exact(bytes)));
    format!("{part} {state} of {whole}")
}
