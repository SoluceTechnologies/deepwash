use std::fs::File;
use std::io;

use tempfile::TempDir;

pub const WIDE_FOLDER_FILES: u64 = 20_000;

pub fn create_wide_folder() -> io::Result<TempDir> {
    let folder = TempDir::new()?;
    for number in 0..WIDE_FOLDER_FILES {
        File::create(folder.path().join(format!("file-{number:05}")))?;
    }
    Ok(folder)
}
