#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Removed,
    Skipped(String),
    Failed(String),
}
