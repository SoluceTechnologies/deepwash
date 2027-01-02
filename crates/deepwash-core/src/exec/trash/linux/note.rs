use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

pub const END_OF_A_NOTE: &str = ".trashinfo";

const WRITTEN_AS_THEY_ARE: &[u8] = b"/-_.!~*'()";

type WriteTime = fn(SystemTime) -> Option<String>;

pub fn write_note(path: &Path, now: SystemTime, write_time: WriteTime) -> Vec<u8> {
    let date = write_time(now).or_else(|| write_time(UNIX_EPOCH));
    let path = encode(path.as_os_str().as_bytes());
    let date = date.unwrap_or_default();
    format!("[Trash Info]\nPath={path}\nDeletionDate={date}\n").into_bytes()
}

fn encode(path: &[u8]) -> String {
    let mut encoded = String::with_capacity(path.len());
    for byte in path {
        if byte.is_ascii_alphanumeric() || WRITTEN_AS_THEY_ARE.contains(byte) {
            encoded.push(char::from(*byte));
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    encoded
}

#[cfg(test)]
mod tests;
