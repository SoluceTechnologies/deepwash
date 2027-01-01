use std::fs;

use deepwash_core::model::Size;
use deepwash_core::units::format_size;

const PROCESS_STATUS: &str = "/proc/self/status";
const PEAK_MEMORY_FIELD: &str = "VmHWM:";

pub fn describe_peak_memory() -> String {
    read_peak_bytes().map_or_else(
        || "not available on this system".to_string(),
        |bytes| format_size(Size::Exact(bytes)),
    )
}

fn read_peak_bytes() -> Option<u64> {
    parse_peak_bytes(&fs::read_to_string(PROCESS_STATUS).ok()?)
}

fn parse_peak_bytes(status: &str) -> Option<u64> {
    let value = status
        .lines()
        .find_map(|line| line.strip_prefix(PEAK_MEMORY_FIELD))?;
    let kibibytes: u64 = value.trim().strip_suffix(" kB")?.parse().ok()?;
    Some(kibibytes * 1024)
}

#[cfg(test)]
mod tests;
