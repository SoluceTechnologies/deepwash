use std::time::{Duration, SystemTime};

use deepwash_core::model::{Item, Size};

use crate::cli::ItemChoice;

const ONE_DAY: Duration = Duration::from_secs(24 * 60 * 60);

#[derive(Debug, Clone, Copy)]
pub struct Filters {
    pub min_size: Option<u64>,
    pub older_than: Option<u32>,
    pub now: SystemTime,
}

impl Filters {
    pub fn read(choice: &ItemChoice) -> Self {
        Self {
            min_size: choice.min_size,
            older_than: choice.older_than,
            now: SystemTime::now(),
        }
    }

    pub fn accept(&self, item: &Item) -> bool {
        self.accept_size(item.size) && self.accept_age(item)
    }

    fn accept_size(&self, size: Size) -> bool {
        self.min_size
            .is_none_or(|minimum| size != Size::Unknown && size.known_bytes() >= minimum)
    }

    fn accept_age(&self, item: &Item) -> bool {
        let Some(days) = self.older_than else {
            return true;
        };
        let was_read_whole = matches!(item.size, Size::Exact(_) | Size::Estimated(_));
        let age = item
            .last_used
            .and_then(|last_used| self.now.duration_since(last_used).ok());
        was_read_whole && age.is_some_and(|age| age >= ONE_DAY * days)
    }
}
