use crate::sanitize::clean_text;

#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum EngineError {
    #[error("the container engine refused: {}", clean_text(.message.as_ref()))]
    Refused { message: String },
    #[error(
        "the container engine cannot be reached: {}. Check that it is running, then try again",
        clean_text(.message.as_ref())
    )]
    Unreachable { message: String },
}
