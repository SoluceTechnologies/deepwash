use std::path::Path;
use std::time::Duration;

use super::files::read_line;

const LIFETIME_WHILE_IT_MAY_REST: Duration = Duration::from_secs(15);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rest {
    Never,
    Possible,
    Asleep,
}

impl Rest {
    pub fn of(device: &Path) -> Self {
        let status = read_line(&device.join("power/runtime_status"));
        let control = read_line(&device.join("power/control"));
        match (status.as_deref(), control.as_deref()) {
            (Some("suspended"), _) => Self::Asleep,
            (Some("unsupported") | None, _) => Self::Never,
            (_, Some("auto")) => Self::Possible,
            _ => Self::Never,
        }
    }

    pub fn choose_lifetime(self, usual: Duration) -> Duration {
        match self {
            Self::Never => usual,
            Self::Possible => LIFETIME_WHILE_IT_MAY_REST,
            Self::Asleep => Duration::ZERO,
        }
    }
}
