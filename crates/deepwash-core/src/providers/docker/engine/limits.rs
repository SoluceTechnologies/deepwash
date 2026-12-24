use std::time::Duration;

use crate::providers::docker::address::Address;

const SSH_OPENING: Duration = Duration::from_secs(45);

#[derive(Debug, Clone, Copy)]
pub struct TimeLimits {
    pub opening: Duration,
    pub listing: Duration,
    pub inspections: Duration,
    pub disk_usage: Duration,
}

impl TimeLimits {
    const USUAL: Self = Self {
        opening: Duration::from_secs(10),
        listing: Duration::from_secs(60),
        inspections: Duration::from_secs(120),
        disk_usage: Duration::from_secs(300),
    };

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
