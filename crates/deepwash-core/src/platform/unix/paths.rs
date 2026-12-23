use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub fn resolve_path(path: &Path) -> io::Result<PathBuf> {
    fs::canonicalize(path)
}

pub fn make_path_literal(path: &Path) -> io::Result<PathBuf> {
    Ok(path.to_path_buf())
}
