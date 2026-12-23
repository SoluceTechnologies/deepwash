use std::path::{Path, PathBuf};

const DATA_VOLUME: &str = "/system/volumes/data";

pub fn normalize_for_comparison(path: &Path) -> PathBuf {
    let lowercase_path = PathBuf::from(path.to_string_lossy().to_lowercase());
    match lowercase_path.strip_prefix(DATA_VOLUME) {
        Ok(path_in_data_volume) => Path::new("/").join(path_in_data_volume),
        Err(_) => lowercase_path,
    }
}

#[cfg(test)]
mod tests;
