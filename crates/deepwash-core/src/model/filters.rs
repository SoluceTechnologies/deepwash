use std::time::{Duration, SystemTime};

use super::Size;

const ONE_DAY: Duration = Duration::from_secs(24 * 60 * 60);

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
        let age = last_used.and_then(|last_used| now.duration_since(last_used).ok());
        was_read_whole && age.is_some_and(|age| age >= ONE_DAY * days)
    }
}

#[cfg(test)]
mod tests;
