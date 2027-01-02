use std::time::SystemTime;

use crate::units::format_date;

pub const UNKNOWN: &str = "unknown";
const SHOWN_AT_MOST: usize = 5;

pub fn list_some_names(names: &[&str]) -> String {
    let shown = names.len().min(SHOWN_AT_MOST);
    let hidden = names.len() - shown;
    let shown = names[..shown].join(", ");
    if hidden == 0 {
        shown
    } else {
        format!("{shown} and {hidden} more")
    }
}

pub fn write_date(date: Option<SystemTime>) -> String {
    date.map_or(UNKNOWN.into(), format_date)
}
