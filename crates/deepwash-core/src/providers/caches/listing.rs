use std::io;

use crate::platform::DirEntryMeta;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    Missing,
    NeedsPermission,
    Unreadable(String),
}

#[derive(Default)]
pub struct Listing {
    pub entries: Vec<DirEntryMeta>,
    pub unreadable_entry: Option<String>,
}

impl Listing {
    pub fn add(&mut self, entry: io::Result<DirEntryMeta>) {
        match entry {
            Ok(entry) => self.entries.push(entry),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => self.unreadable_entry = Some(error.to_string()),
        }
    }
}
