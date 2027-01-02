use crate::model::Size;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Removed,
    Trashed,
    Skipped(String),
    Failed(String),
}

impl Outcome {
    pub(crate) fn count_as_freed(&self, size: Size) -> Size {
        match self {
            Self::Trashed => Size::Exact(0),
            Self::Removed | Self::Skipped(_) | Self::Failed(_) => size,
        }
    }
}
