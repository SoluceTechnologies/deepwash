mod disks;
mod health;
mod memory;
mod network;
mod processor;
mod programs;
mod rates;
mod sampler;
mod snapshot;

pub use health::{Health, Penalty, RecentLoad, judge_health, write_apart, write_share};
pub use sampler::Sampler;
pub use snapshot::{
    Battery, BatteryState, DiskUse, Fan, Graphics, Memory, Missing, NetworkRates, Part, Percent,
    Processor, ProgramUse, Rate, Sensors, Snapshot, Temperature,
};

#[cfg(test)]
#[allow(
    clippy::disallowed_methods,
    reason = "a test starts a program that only waits"
)]
mod tests;
