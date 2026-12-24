use std::time::SystemTime;

use super::Size;
use crate::units::has_reached_age;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Filters {
    pub min_size: Option<u64>,
    pub older_than: Option<u32>,
}

impl Filters {
    pub fn are_given(&self) -> bool {
        self.min_size.is_some() || self.older_than.is_some()
    }

    pub fn accept(&self, size: Size, last_used: Option<SystemTime>, now: SystemTime) -> bool {
        self.accept_size(size) && self.accept_age(size, last_used, now)
    }

    fn accept_size(&self, size: Size) -> bool {
        self.min_size
            .is_none_or(|minimum| size != Size::Unknown && size.known_bytes() >= minimum)
    }

    fn accept_age(&self, size: Size, last_used: Option<SystemTime>, now: SystemTime) -> bool {
        let Some(days) = self.older_than else {
            return true;
        };
        let was_read_whole = matches!(size, Size::Exact(_) | Size::Estimated(_));
        was_read_whole && last_used.is_some_and(|date| has_reached_age(date, now, days))
    }
}

#[cfg(test)]
mod tests;
