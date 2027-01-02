use deepwash_core::touch_id::{Managed, TouchId, TouchIdState};
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct TouchIdEntry {
    pub state: &'static str,
    pub skips_other_rules: bool,
    pub managed: Option<bool>,
}

impl From<&TouchId> for TouchIdEntry {
    fn from(found: &TouchId) -> Self {
        Self {
            state: match found.state {
                TouchIdState::Off => "off",
                TouchIdState::On => "on",
                TouchIdState::OnByAnotherLine(_) => "on_by_another_line",
                TouchIdState::OnInSudoItself => "on_in_sudo",
            },
            skips_other_rules: found.skips_other_rules,
            managed: match found.managed {
                Managed::Yes => Some(true),
                Managed::No => Some(false),
                Managed::NotKnown => None,
            },
        }
    }
}
