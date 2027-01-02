use std::fs::File;
use std::io::{Read, Seek, SeekFrom};

pub fn read_at(mut file: &File, position: u64, length: usize) -> Option<Vec<u8>> {
    let mut bytes = vec![0; length];
    file.seek(SeekFrom::Start(position)).ok()?;
    file.read_exact(&mut bytes).ok()?;
    Some(bytes)
}

pub fn read_short(bytes: &[u8], position: usize) -> Option<u16> {
    let bytes = bytes.get(position..position.checked_add(2)?)?;
    Some(u16::from_le_bytes(bytes.try_into().ok()?))
}

pub fn read_long(bytes: &[u8], position: usize) -> Option<u32> {
    let bytes = bytes.get(position..position.checked_add(4)?)?;
    Some(u32::from_le_bytes(bytes.try_into().ok()?))
}
