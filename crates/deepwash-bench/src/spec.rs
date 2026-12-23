use std::path::PathBuf;

pub const MIN_FILES: u64 = 100;

pub struct TreeSpec {
    pub files: u64,
    pub seed: u64,
}

#[derive(Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Truth {
    pub entries: u64,
    pub allocated_bytes: u64,
    pub artifacts: Vec<PathBuf>,
    pub traps: Vec<PathBuf>,
}
