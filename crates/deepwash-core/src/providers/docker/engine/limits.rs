use std::time::Duration;

use crate::providers::docker::address::Address;

const SSH_OPENING: Duration = Duration::from_secs(45);
const LISTING: Duration = Duration::from_secs(60);
const CACHE_REMOVAL: Duration = Duration::from_secs(1_800);
pub const LONGEST_CACHE_REMOVAL: Duration = LISTING.saturating_add(CACHE_REMOVAL);

#[derive(Debug, Clone, Copy)]
pub struct TimeLimits {
    pub opening: Duration,
    pub listing: Duration,
    pub inspections: Duration,
    pub disk_usage: Duration,
    pub removal: Duration,
    pub cache_removal: Duration,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    OneObject,
    BuildCache,
}

impl TimeLimits {
    const USUAL: Self = Self {
        opening: Duration::from_secs(10),
        listing: LISTING,
        inspections: Duration::from_secs(120),
        disk_usage: Duration::from_secs(300),
        removal: Duration::from_secs(300),
        cache_removal: CACHE_REMOVAL,
    };

    pub fn choose_for_change(self, change: Change) -> Duration {
        match change {
            Change::OneObject => self.removal,
            Change::BuildCache => self.cache_removal,
        }
    }

    pub fn choose_for(address: &Address) -> Self {
        match address {
            Address::Ssh(_) => Self {
                opening: SSH_OPENING,
                ..Self::USUAL
            },
            _ => Self::USUAL,
        }
    }
}
