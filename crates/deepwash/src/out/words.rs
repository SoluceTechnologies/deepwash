use std::time::SystemTime;

use deepwash_core::model::Size;
use deepwash_core::units::format_size;

const SECONDS_IN_A_DAY: u64 = 24 * 60 * 60;

pub fn say_size(size: Size) -> String {
    let known = format_size(Size::Exact(size.known_bytes()));
    match size {
        Size::Exact(_) => known,
        Size::AtLeast(_) => format!("at least {known}"),
        Size::Estimated(_) => format!("estimated {known}"),
        Size::Unknown => "unknown size".into(),
    }
}

pub fn say_count(count: usize, name: &str) -> String {
    if count == 1 {
        format!("1 {name}")
    } else {
        format!("{count} {name}s")
    }
}

pub fn say_age(changed: Option<SystemTime>, now: SystemTime) -> String {
    let age = changed.and_then(|changed| now.duration_since(changed).ok());
    match age.map(|age| age.as_secs() / SECONDS_IN_A_DAY) {
        None => "unknown age".into(),
        Some(0) => "today".into(),
        Some(1) => "1 day".into(),
        Some(days) => format!("{days} days"),
    }
}

pub fn find_width(texts: impl Iterator<Item = String>) -> usize {
    texts.map(|text| text.chars().count()).max().unwrap_or(0)
}

#[cfg(test)]
mod tests;
