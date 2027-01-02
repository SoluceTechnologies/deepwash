use std::time::{Duration, SystemTime};

use super::git::END_OF_PATH;
use crate::platform::Meta;

const START_OF_THE_PATH: u8 = b'\t';
const END_OF_A_LINE: u8 = b'\n';
const LINES_ABOUT_A_FILE: usize = 5;
const START_OF_THE_DATE: &str = "  mtime: ";
const START_OF_THE_SIZE: &str = "  size: ";
const ANOTHER_REPOSITORY: &[u8] = b"160000 ";

#[derive(Debug, PartialEq, Eq)]
pub struct IndexEntry<'answer> {
    pub path: &'answer [u8],
    pub version: &'answer [u8],
    written: Written,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Written {
    seconds: u64,
    nanoseconds: u32,
    size: u32,
}

pub fn read_index_entries(answer: &[u8]) -> Option<Vec<IndexEntry<'_>>> {
    let mut entries = Vec::new();
    let mut rest = answer;
    while !rest.is_empty() {
        let (start, after) = split_at_first(rest, END_OF_PATH)?;
        let (version, path) = split_at_first(start, START_OF_THE_PATH)?;
        let ends = after.iter().enumerate();
        let mut ends = ends.filter(|(_, byte)| **byte == END_OF_A_LINE);
        let (end, _) = ends.nth(LINES_ABOUT_A_FILE - 1)?;
        entries.push(IndexEntry {
            path,
            version,
            written: Written::read(&after[..end])?,
        });
        rest = &after[end + 1..];
    }
    Some(entries)
}

pub fn split_at_first(text: &[u8], mark: u8) -> Option<(&[u8], &[u8])> {
    let place = text.iter().position(|byte| *byte == mark)?;
    Some((&text[..place], &text[place + 1..]))
}

impl Written {
    fn read(lines: &[u8]) -> Option<Self> {
        let lines = str::from_utf8(lines).ok()?;
        let find = |start: &str| lines.lines().find_map(|line| line.strip_prefix(start));
        let (seconds, nanoseconds) = find(START_OF_THE_DATE)?.split_once(':')?;
        let (size, _) = find(START_OF_THE_SIZE)?.split_once('\t')?;
        Some(Self {
            seconds: seconds.parse().ok()?,
            nanoseconds: nanoseconds.parse().ok()?,
            size: size.parse().ok()?,
        })
    }
}

impl IndexEntry<'_> {
    pub fn is_another_repository(&self) -> bool {
        self.version.starts_with(ANOTHER_REPOSITORY)
    }

    pub fn is_surely_unchanged(&self, found: &Meta, index_written: SystemTime) -> bool {
        let written = self.written;
        let date = Duration::new(written.seconds, written.nanoseconds);
        let round = |date: SystemTime| {
            let since = date.duration_since(SystemTime::UNIX_EPOCH).ok()?;
            Some(if written.nanoseconds == 0 {
                Duration::from_secs(since.as_secs())
            } else {
                since
            })
        };
        let was_written_before_the_index = round(index_written).is_some_and(|index| date < index);
        was_written_before_the_index
            && round(found.modified) == Some(date)
            && found.len & u64::from(u32::MAX) == u64::from(written.size)
    }
}
