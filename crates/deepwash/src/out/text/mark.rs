use deepwash_core::model::{Item, State};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    Ticked,
    NotTicked,
    NotAvailable,
}

impl Mark {
    pub fn choose(item: &Item, is_ticked: bool) -> Self {
        match item.state {
            State::Protected(_) | State::Skipped(_) => Self::NotAvailable,
            State::Available if is_ticked => Self::Ticked,
            State::Available => Self::NotTicked,
        }
    }

    pub fn write(self) -> &'static str {
        match self {
            Self::Ticked => "[x]",
            Self::NotTicked => "[ ]",
            Self::NotAvailable => "[-]",
        }
    }
}
