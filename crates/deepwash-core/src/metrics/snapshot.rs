use std::path::PathBuf;
use std::time::{Duration, SystemTime};

#[derive(Debug, Clone, PartialEq)]
pub struct Snapshot {
    pub at: SystemTime,
    pub uptime: Option<Duration>,
    pub processor: Processor,
    pub memory: Memory,
    pub disks: Vec<DiskUse>,
    pub network: Option<NetworkRates>,
    pub graphics: Vec<Graphics>,
    pub sensors: Sensors,
    pub battery: Option<Battery>,
    pub programs: Option<Vec<ProgramUse>>,
    pub missing: Vec<Missing>,
    pub is_complete: bool,
}

impl Snapshot {
    pub(super) fn has_failed(&self, part: Part) -> bool {
        let mut missing = self.missing.iter();
        missing.any(|missing| missing.what == part && missing.is_failure)
    }

    pub(super) fn start_at(moment: SystemTime) -> Self {
        Self {
            at: moment,
            uptime: None,
            processor: Processor::default(),
            memory: Memory::default(),
            disks: Vec::new(),
            network: None,
            graphics: Vec::new(),
            sensors: Sensors::default(),
            battery: None,
            programs: None,
            missing: Vec::new(),
            is_complete: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct Percent(f64);

impl Percent {
    pub fn new(value: f64) -> Option<Self> {
        value.is_finite().then(|| Self(value.clamp(0.0, 100.0)))
    }

    pub fn of(part: u64, whole: u64) -> Option<Self> {
        Self::new(part as f64 * 100.0 / whole as f64)
    }

    pub fn value(self) -> f64 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Rate {
    pub bytes_per_second: u64,
}

impl Rate {
    pub(super) fn from_measure(bytes_per_second: f64) -> Self {
        Self {
            bytes_per_second: bytes_per_second.round() as u64,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Processor {
    pub total: Option<Percent>,
    pub cores: Vec<Percent>,
    pub load: Option<[f64; 3]>,
    pub name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Memory {
    pub total: Option<u64>,
    pub used: Option<u64>,
    pub available: Option<u64>,
    pub swap_total: Option<u64>,
    pub swap_used: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiskUse {
    pub place: PathBuf,
    pub total: Option<u64>,
    pub free: Option<u64>,
    pub is_remote: bool,
    pub read: Option<Rate>,
    pub written: Option<Rate>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NetworkRates {
    pub received: Rate,
    pub sent: Rate,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Graphics {
    pub name: String,
    pub busy: Option<Percent>,
    pub memory_total: Option<u64>,
    pub memory_used: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Sensors {
    pub temperatures: Vec<Temperature>,
    pub fans: Vec<Fan>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Temperature {
    pub name: String,
    pub celsius: f64,
    pub critical: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fan {
    pub name: String,
    pub turns_per_minute: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Battery {
    pub charge: Option<Percent>,
    pub state: Option<BatteryState>,
    pub capacity_left: Option<Percent>,
    pub has_unread_cell: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BatteryState {
    Charging,
    Discharging,
    Full,
    NotCharging,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProgramUse {
    pub name: String,
    pub count: u32,
    pub processor: Option<Percent>,
    pub memory: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Missing {
    pub what: Part,
    pub why: String,
    pub is_failure: bool,
}

impl Missing {
    pub(crate) fn new(what: Part, why: impl Into<String>) -> Self {
        Self {
            what,
            why: why.into(),
            is_failure: true,
        }
    }

    pub(crate) fn without_failure(what: Part, why: impl Into<String>) -> Self {
        Self {
            is_failure: false,
            ..Self::new(what, why)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Part {
    Rates,
    Uptime,
    Processor,
    ProcessorName,
    Load,
    Memory,
    Swap,
    Disks,
    DiskActivity,
    Network,
    Graphics,
    Temperatures,
    Fans,
    Battery,
    Programs,
}
