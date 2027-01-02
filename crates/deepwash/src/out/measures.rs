mod hardware;
mod sensors;

use deepwash_core::metrics::{Part, Penalty, Percent, Snapshot, write_share};

use super::gaps::{awaits_rates, tells_something};
use super::words::say_count;
use crate::commands::Sample;
use crate::exit::NOT_AVAILABLE;
use hardware::{
    describe_disk, describe_graphics, describe_memory, describe_network, describe_processor,
    describe_swap,
};
pub use sensors::say_degrees;
use sensors::{describe_battery, describe_sensors};

const AWAITED: &str = "with the next sample";
const POINTS_THAT_ARE_MANY: u8 = 25;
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
    write_share(share)
}

pub fn is_heavy(points: u8) -> bool {
    points >= POINTS_THAT_ARE_MANY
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
