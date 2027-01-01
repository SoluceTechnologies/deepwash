use std::path::PathBuf;

pub const MIN_FILES: u64 = 200;

pub struct TreeSpec {
    pub files: u64,
    pub seed: u64,
    pub small_files: u64,
}

#[derive(Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Truth {
    pub entries: u64,
    pub allocated_bytes: u64,
    pub artifacts: Vec<PathBuf>,
    pub traps: Vec<PathBuf>,
    pub caches: Vec<PathBuf>,
    pub cache_traps: Vec<PathBuf>,
}
