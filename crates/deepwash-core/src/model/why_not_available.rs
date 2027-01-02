const IN_SHORT: &str = "not available";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WhyNotAvailable {
    pub text: String,
    pub in_short: &'static str,
}

impl WhyNotAvailable {
    pub fn new(text: impl Into<String>, in_short: &'static str) -> Self {
        Self {
            text: text.into(),
            in_short,
        }
    }
}

impl From<String> for WhyNotAvailable {
    fn from(text: String) -> Self {
        Self::new(text, IN_SHORT)
    }
}

impl From<&str> for WhyNotAvailable {
    fn from(text: &str) -> Self {
        Self::new(text, IN_SHORT)
    }
}
