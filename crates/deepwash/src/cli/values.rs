use std::path::Path;

use deepwash_core::units::parse_size;

pub fn read_size(text: &str) -> Result<u64, String> {
    parse_size(text).map_err(|error| {
        format!("{error}. Write a number of bytes, or a number followed by K, M, G or T")
    })
}

pub fn read_folder_name(text: &str) -> Result<String, String> {
    if Path::new(text).file_name() == Some(text.as_ref()) {
        return Ok(text.to_string());
    }
    Err("write the name of a folder, not a path".into())
}
