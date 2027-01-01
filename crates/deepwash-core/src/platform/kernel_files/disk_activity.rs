use std::collections::HashMap;

const NAME_FIELD: usize = 2;
const SECTORS_READ_FIELD: usize = 5;
const SECTORS_WRITTEN_FIELD: usize = 9;
const SECTOR_BYTES: u64 = 512;

pub fn parse_disk_activity(text: &str) -> HashMap<String, [u64; 2]> {
    text.lines().filter_map(parse_disk).collect()
}

fn parse_disk(line: &str) -> Option<(String, [u64; 2])> {
    let fields: Vec<&str> = line.split_whitespace().collect();
    let count_bytes = |field: usize| {
        let sectors: u64 = fields.get(field)?.parse().ok()?;
        Some(sectors.saturating_mul(SECTOR_BYTES))
    };
    let counts = [
        count_bytes(SECTORS_READ_FIELD)?,
        count_bytes(SECTORS_WRITTEN_FIELD)?,
    ];
    Some((fields.get(NAME_FIELD)?.to_string(), counts))
}
