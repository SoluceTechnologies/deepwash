use std::path::{Path, PathBuf};

pub fn normalize_for_comparison(path: &Path) -> PathBuf {
    path.to_path_buf()
}
