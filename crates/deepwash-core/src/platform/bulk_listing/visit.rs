use std::io;

use super::entries::{BulkEntry, parse_entries};

const BUFFER_BYTES: usize = 32 * 1024;

#[derive(Debug, PartialEq, Eq)]
pub enum BulkOutcome {
    Complete,
    NotStarted,
}

pub fn visit_entries(
    read_next_entries: &mut dyn FnMut(&mut [u8]) -> io::Result<usize>,
    visit: &mut dyn FnMut(BulkEntry),
) -> io::Result<BulkOutcome> {
    let mut buffer = vec![0; BUFFER_BYTES];
    let mut is_first_answer = true;
    loop {
        match read_entries(read_next_entries, &mut buffer) {
            Ok(entries) if entries.is_empty() => return Ok(BulkOutcome::Complete),
            Ok(entries) => entries
                .into_iter()
                .filter(|entry| entry.name != b"." && entry.name != b"..")
                .for_each(&mut *visit),
            Err(_) if is_first_answer => return Ok(BulkOutcome::NotStarted),
            Err(error) => return Err(error),
        }
        is_first_answer = false;
    }
}

fn read_entries<'buffer>(
    read_next_entries: &mut dyn FnMut(&mut [u8]) -> io::Result<usize>,
    buffer: &'buffer mut [u8],
) -> io::Result<Vec<BulkEntry<'buffer>>> {
    let count = read_next_entries(buffer)?;
    parse_entries(buffer, count).ok_or_else(damaged_listing_error)
}

fn damaged_listing_error() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "the system returned a damaged folder listing",
    )
}
