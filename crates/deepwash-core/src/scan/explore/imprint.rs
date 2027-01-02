use std::hash::{DefaultHasher, Hash, Hasher};

use crate::platform::{DirEntryMeta, Kind};

pub fn imprint(entry: &DirEntryMeta) -> u64 {
    let meta = &entry.meta;
    let mut hasher = DefaultHasher::new();
    (&entry.name, meta.identity).hash(&mut hasher);
    if meta.kind != Kind::Dir {
        (meta.len, meta.modified).hash(&mut hasher);
    }
    hasher.finish()
}
