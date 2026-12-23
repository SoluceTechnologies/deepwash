#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ParseSizeError {
    #[error("invalid size '{text}'")]
    NotANumber { text: String },
    #[error("invalid size '{text}'")]
    TrailingPoint { text: String },
    #[error("invalid size '{text}'")]
    Negative { text: String },
    #[error("invalid size '{text}'")]
    NotFinite { text: String },
}
