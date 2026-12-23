use std::io;
use std::path::Path;

use crate::platform::{DirEntryMeta, read_dir_meta};

pub fn list_folder(folder: &Path) -> io::Result<Vec<DirEntryMeta>> {
    let mut entries = Vec::new();
    let mut first_error = None;
    read_dir_meta(folder, &mut |entry| match entry {
        Ok(entry) => entries.push(entry),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => first_error = first_error.take().or(Some(error)),
    })?;
    first_error.map_or(Ok(entries), Err)
}
