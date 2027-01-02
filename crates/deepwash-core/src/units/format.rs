use crate::model::Size;

pub fn format_size(size: Size) -> String {
    match size {
        Size::Unknown | Size::AtLeast(0) => "unknown".to_string(),
        Size::Exact(bytes) => format_bytes(bytes),
        Size::AtLeast(bytes) => format!("≥ {}", format_bytes(bytes)),
        Size::Estimated(bytes) => format!("~{}", format_bytes(bytes)),
    }
}

pub fn group_digits(number: u64) -> String {
    const DIGITS_OF_A_GROUP: usize = 3;
    let digits = number.to_string();
    let mut written = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(DIGITS_OF_A_GROUP) {
            written.push(',');
        }
        written.push(digit);
    }
    written
}

fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    const ROUNDS_UP_TO_NEXT_UNIT: f64 = 999.5;
    let mut value = bytes as f64;
    let mut unit_index = 0;
    while value >= ROUNDS_UP_TO_NEXT_UNIT && unit_index < UNITS.len() - 1 {
        value /= 1000.0;
        unit_index += 1;
    }
    let decimals = if value >= 100.0 { 0 } else { 1 };
    let number = format!("{value:.decimals$}");
    let number = number.strip_suffix(".0").unwrap_or(&number);
    format!("{number} {}", UNITS[unit_index])
}

#[cfg(test)]
mod tests;
