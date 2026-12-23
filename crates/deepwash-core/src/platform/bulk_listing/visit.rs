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
    let Ok(mut count) = read_next_entries(&mut buffer) else {
        return Ok(BulkOutcome::NotStarted);
    };
    while count > 0 {
        for entry in parse_entries(&buffer, count).ok_or_else(damaged_listing_error)? {
            if entry.name != b"." && entry.name != b".." {
                visit(entry);
            }
        }
        count = read_next_entries(&mut buffer)?;
    }
    Ok(BulkOutcome::Complete)
}

fn damaged_listing_error() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "the system returned a damaged folder listing",
    )
}
