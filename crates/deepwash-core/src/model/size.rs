use std::ops::Add;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Size {
    Exact(u64),
    AtLeast(u64),
    Estimated(u64),
    Unknown,
}

impl Size {
    pub fn known_bytes(self) -> u64 {
        match self {
            Self::Exact(bytes) | Self::AtLeast(bytes) | Self::Estimated(bytes) => bytes,
            Self::Unknown => 0,
        }
    }

    pub fn tells_something(self) -> bool {
        !matches!(self, Self::Unknown | Self::AtLeast(0))
    }

    #[must_use]
    pub(crate) fn leave_out(self, part: u64) -> Self {
        match self {
            Self::Exact(bytes) => Self::Exact(bytes.saturating_sub(part)),
            Self::AtLeast(bytes) => Self::AtLeast(bytes.saturating_sub(part)),
            Self::Estimated(bytes) => Self::Estimated(bytes.saturating_sub(part)),
            Self::Unknown => Self::Unknown,
        }
    }

    #[must_use]
    pub fn as_estimate(self) -> Self {
        match self {
            Self::Exact(bytes) => Self::Estimated(bytes),
            other => other,
        }
    }

    #[must_use]
    pub fn as_lower_bound(self) -> Self {
        match self {
            Self::Exact(bytes) | Self::Estimated(bytes) => Self::AtLeast(bytes),
            other => other,
        }
    }
}

impl Add for Size {
    type Output = Size;

    fn add(self, other: Size) -> Size {
        use Size::*;
        match (self, other) {
            (Exact(left), Exact(right)) => Exact(left.saturating_add(right)),
            (Exact(left) | Estimated(left), Estimated(right)) | (Estimated(left), Exact(right)) => {
                Estimated(left.saturating_add(right))
            }
            (AtLeast(left), Exact(right) | AtLeast(right) | Estimated(right))
            | (Exact(right) | Estimated(right), AtLeast(left)) => {
                AtLeast(left.saturating_add(right))
            }
            (Unknown, Unknown) => Unknown,
            (Unknown, Exact(known) | AtLeast(known) | Estimated(known))
            | (Exact(known) | AtLeast(known) | Estimated(known), Unknown) => AtLeast(known),
        }
    }
}

#[cfg(test)]
mod tests;
