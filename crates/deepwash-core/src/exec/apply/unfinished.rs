use super::report::NOTHING_FREED;
use crate::journal::Outcome;
use crate::model::Size;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unfinished {
    pub outcome: Outcome,
    pub freed: Size,
}

impl Unfinished {
    pub fn left_whole(outcome: Outcome) -> Self {
        Self {
            outcome,
            freed: NOTHING_FREED,
        }
    }

    pub fn maybe_partly_gone(reason: String) -> Self {
        Self {
            outcome: Outcome::Failed(reason),
            freed: Size::Unknown,
        }
    }
}
