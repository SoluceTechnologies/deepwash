use std::path::{Path, is_separator};

use deepwash_core::sanitize::escape_text;

const SHORT_NAME: &str = "~";

#[derive(Debug, Clone, Default)]
pub struct Home {
    folder: String,
}

impl Home {
    pub fn new(folder: &Path) -> Self {
        let is_root = folder.parent().is_none();
        Self {
            folder: if is_root {
                String::new()
            } else {
                escape_text(folder.as_os_str())
            },
        }
    }

    pub fn shorten(&self, place: &str) -> String {
        replace_start(place, &self.folder, SHORT_NAME)
    }

    pub fn write_in_full(&self, place: &str) -> String {
        if self.folder.is_empty() {
            return place.into();
        }
        replace_start(place, SHORT_NAME, &self.folder)
    }
}

fn replace_start(place: &str, start: &str, replacement: &str) -> String {
    let below = place.strip_prefix(start).filter(|_| !start.is_empty());
    match below {
        Some(below) if below.is_empty() || below.starts_with(is_separator) => {
            format!("{replacement}{below}")
        }
        _ => place.into(),
    }
}

#[cfg(test)]
mod tests;
