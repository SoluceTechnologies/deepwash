use std::path::{Path, PathBuf};

pub(super) fn remove_trailing_separator(path: &Path) -> PathBuf {
    path.components().collect()
}

#[cfg(test)]
mod tests;
