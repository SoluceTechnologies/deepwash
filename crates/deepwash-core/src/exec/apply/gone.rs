use crate::journal::Outcome;
use crate::model::Size;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gone {
    ForGood(Size),
    ToTheTrash(Size),
    AfterARestart(Size),
}

impl Gone {
    pub fn describe(self) -> (Outcome, Size) {
        match self {
            Self::ForGood(size) | Self::AfterARestart(size) => (Outcome::Removed, size),
            Self::ToTheTrash(size) => (Outcome::Trashed, size),
        }
    }
}
