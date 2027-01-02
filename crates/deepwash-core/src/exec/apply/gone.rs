use crate::journal::Outcome;
use crate::model::Size;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gone {
    ForGood(Size),
    ToTheTrash {
        size: Size,
        has_changed_on_the_way: bool,
    },
}

impl Gone {
    pub fn has_changed_on_the_way(self) -> bool {
        match self {
            Self::ForGood(_) => false,
            Self::ToTheTrash {
                has_changed_on_the_way,
                ..
            } => has_changed_on_the_way,
        }
    }

    pub fn describe(self) -> (Outcome, Size) {
        match self {
            Self::ForGood(size) => (Outcome::Removed, size),
            Self::ToTheTrash { size, .. } => (Outcome::Trashed, size),
        }
    }
}
