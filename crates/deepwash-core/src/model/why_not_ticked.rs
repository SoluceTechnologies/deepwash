#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Weight {
    Passing,
    Lasting,
    OnlyCopy,
    Decided,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WhyNotTicked {
    pub text: String,
    pub weight: Weight,
}

impl WhyNotTicked {
    pub fn new(text: impl Into<String>, weight: Weight) -> Self {
        Self {
            text: text.into(),
            weight,
        }
    }
}
