use crate::model::Size;

const UNITS: [(&str, f64); 12] = [
    ("B", 1.0),
    ("bytes", 1.0),
    ("kB", 1e3),
    ("MB", 1e6),
    ("GB", 1e9),
    ("TB", 1e12),
    ("PB", 1e15),
    ("EB", 1e18),
    ("KiB", 1024.0),
    ("MiB", 1_048_576.0),
    ("GiB", 1_073_741_824.0),
    ("TiB", 1_099_511_627_776.0),
];

pub fn read_human_size(written: &str) -> Size {
    parse_bytes(written).map_or(Size::Unknown, Size::Estimated)
}

#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the number has only digits and a point, so it is positive, and a conversion never wraps"
)]
fn parse_bytes(written: &str) -> Option<u64> {
    let is_part_of_number = |character: char| character.is_ascii_digit() || character == '.';
    let end = written.find(|character| !is_part_of_number(character))?;
    let (number, unit) = written.split_at(end);
    let (_, factor) = UNITS.iter().find(|(name, _)| *name == unit)?;
    let number: f64 = number.parse().ok()?;
    Some((number * factor).round() as u64)
}
