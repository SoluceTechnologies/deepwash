use std::io;
use std::path::PathBuf;

use crate::platform::DirEntryMeta;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    Missing,
    NeedsPermission,
    OnARemoteMount(PathBuf),
    Unreadable(String),
}

#[derive(Default)]
pub struct Listing {
    pub entries: Vec<DirEntryMeta>,
    pub unreadable_entry: Option<String>,
    pub remote_mounts: Vec<PathBuf>,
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
