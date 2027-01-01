#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Removed,
    Trashed,
    Skipped(String),
    Failed(String),
}
