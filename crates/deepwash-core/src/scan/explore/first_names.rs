use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::sync::Mutex;

use super::node::FolderId;
use crate::model::FileIdentity;
use crate::scan::locking::lock;

const TABLE_COUNT: usize = 64;

type VolumeAndFile = (u64, u128);

pub struct FirstNames {
    small_tables: [Mutex<HashMap<VolumeAndFile, FolderId>>; TABLE_COUNT],
}

impl FirstNames {
    pub fn new() -> Self {
        Self {
            small_tables: std::array::from_fn(|_| Mutex::default()),
        }
    }

    pub fn find_or_record(&self, file: &FileIdentity, folder: FolderId) -> Option<FolderId> {
        let table_index = file.file as usize % TABLE_COUNT;
        let mut table = lock(&self.small_tables[table_index]);
        match table.entry((file.volume, file.file)) {
            Entry::Occupied(first) => Some(*first.get()),
            Entry::Vacant(free) => {
                free.insert(folder);
                None
            }
        }
    }
}
