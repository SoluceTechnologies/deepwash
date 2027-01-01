use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct StatusEntry {
    pub at: i64,
    pub complete: bool,
    pub health: HealthEntry,
    pub uptime: Option<u64>,
    pub processor: ProcessorEntry,
    pub memory: MemoryEntry,
    pub disks: Vec<DiskEntry>,
    pub network: Option<NetworkEntry>,
    pub graphics: Vec<GraphicsEntry>,
    pub temperatures: Vec<TemperatureEntry>,
    pub fans: Vec<FanEntry>,
    pub battery: Option<BatteryEntry>,
    pub programs: Option<Vec<ProgramEntry>>,
    pub missing: Vec<MissingEntry>,
}

#[derive(Debug, Serialize)]
pub struct HealthEntry {
    pub score: u8,
    pub reasons: Vec<ReasonEntry>,
    pub not_checked: Vec<&'static str>,
}

#[derive(Debug, Serialize)]
pub struct ReasonEntry {
    pub part: &'static str,
    pub points: u8,
    pub text: String,
}

#[derive(Debug, Serialize)]
pub struct ProcessorEntry {
    pub name: Option<String>,
    pub percent: Option<f64>,
    pub cores: Vec<f64>,
    pub load: Option<[f64; 3]>,
}

#[derive(Debug, Serialize)]
pub struct MemoryEntry {
    pub total: Option<u64>,
    pub used: Option<u64>,
    pub available: Option<u64>,
    pub swap_total: Option<u64>,
    pub swap_used: Option<u64>,
}

#[derive(Debug, Serialize)]
pub struct DiskEntry {
    pub id: String,
    pub path: Option<String>,
    pub remote: bool,
    pub total: Option<u64>,
    pub free: Option<u64>,
    pub read_per_second: Option<u64>,
    pub written_per_second: Option<u64>,
    pub smart_state: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct NetworkEntry {
    pub received_per_second: u64,
    pub sent_per_second: u64,
}

#[derive(Debug, Serialize)]
pub struct GraphicsEntry {
    pub name: String,
    pub percent: Option<f64>,
    pub memory_total: Option<u64>,
    pub memory_used: Option<u64>,
}

#[derive(Debug, Serialize)]
pub struct TemperatureEntry {
    pub name: String,
    pub celsius: f64,
    pub critical: Option<f64>,
}

#[derive(Debug, Serialize)]
pub struct FanEntry {
    pub name: String,
    pub turns_per_minute: u64,
}

#[derive(Debug, Serialize)]
pub struct BatteryEntry {
    pub charge_percent: Option<f64>,
    pub state: Option<&'static str>,
    pub capacity_left_percent: Option<f64>,
}

#[derive(Debug, Serialize)]
pub struct ProgramEntry {
    pub name: String,
    pub count: u32,
    pub percent: Option<f64>,
    pub memory: u64,
}

#[derive(Debug, Serialize)]
pub struct MissingEntry {
    pub part: &'static str,
    pub why: String,
    pub is_failure: bool,
}
