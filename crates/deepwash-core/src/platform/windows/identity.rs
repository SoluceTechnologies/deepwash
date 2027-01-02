use std::io;

use windows::Win32::Storage::FileSystem::FILE_ID_128;

use super::times::to_known_time;
use crate::model::FileIdentity;

const NOT_SUPPORTED_BY_THE_FILESYSTEM: u128 = 0;
const NOT_REPRESENTABLE: u128 = u128::MAX;

pub fn identify(
    volume: u64,
    identifier: FILE_ID_128,
    creation_time: i64,
) -> io::Result<FileIdentity> {
    match u128::from_le_bytes(identifier.Identifier) {
        NOT_SUPPORTED_BY_THE_FILESYSTEM | NOT_REPRESENTABLE => Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "this filesystem does not identify its files",
        )),
        file => Ok(FileIdentity {
            volume,
            file,
            created: to_known_time(creation_time),
        }),
    }
}

#[cfg(test)]
mod tests;
