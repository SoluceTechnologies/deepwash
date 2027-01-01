use std::collections::HashMap;
use std::sync::Mutex;

use super::locking::lock;
use crate::platform::Meta;

const TABLE_COUNT: usize = 64;

#[derive(PartialEq, Eq, Hash)]
struct FileKey {
    volume: u64,
    file: u128,
}

pub struct LinkedFile {
    key: FileKey,
    allocated: u64,
    link_count: Option<u64>,
}

impl LinkedFile {
    pub fn new(meta: &Meta, allocated: u64, link_count: Option<u64>) -> Self {
        Self {
            key: FileKey {
                volume: meta.identity.volume,
                file: meta.identity.file,
            },
            allocated,
            link_count,
        }
    }
}

#[derive(Default)]
struct SeenFile {
    allocated: u64,
    link_count: Option<u64>,
    names_seen: u64,
}

impl SeenFile {
    fn has_name_outside(&self) -> bool {
        self.link_count
            .is_some_and(|link_count| link_count > self.names_seen)
    }
}

#[derive(Default)]
pub struct LinkedBytes {
    pub recoverable: u64,
    pub shared: u64,
    pub has_unknown_link_count: bool,
}

impl LinkedBytes {
    fn add(&mut self, file: &SeenFile) {
        let total = if file.has_name_outside() {
            &mut self.shared
        } else {
            &mut self.recoverable
        };
        *total = total.saturating_add(file.allocated);
        self.has_unknown_link_count |= file.link_count.is_none();
    }
}

pub struct LinkedFiles {
    small_tables: [Mutex<HashMap<FileKey, SeenFile>>; TABLE_COUNT],
}

impl LinkedFiles {
    pub fn new() -> Self {
        Self {
            small_tables: std::array::from_fn(|_| Mutex::default()),
        }
    }

    pub fn record(&self, file: LinkedFile) -> bool {
        let table_index = file.key.file as usize % TABLE_COUNT;
        let mut table = lock(&self.small_tables[table_index]);
        let seen = table.entry(file.key).or_default();
        seen.allocated = seen.allocated.max(file.allocated);
        seen.link_count = seen.link_count.max(file.link_count);
        seen.names_seen += 1;
        seen.names_seen == 1
    }

    pub fn sum_bytes(&self) -> LinkedBytes {
        let mut bytes = LinkedBytes::default();
        for table in &self.small_tables {
            for file in lock(table).values() {
                bytes.add(file);
            }
        }
        bytes
    }
}
