use crate::platform::{DirEntryMeta, Kind};

#[derive(Debug)]
pub enum FileName {
    Is(&'static str),
    EndsWith(&'static str),
    FolderEndsWith(&'static str),
}

impl FileName {
    fn describes(&self, entry: &DirEntryMeta) -> bool {
        let name = entry.name.as_encoded_bytes();
        match self {
            Self::Is(expected) => name == expected.as_bytes() && entry.meta.kind == Kind::File,
            Self::EndsWith(ending) => {
                name.ends_with(ending.as_bytes()) && entry.meta.kind == Kind::File
            }
            Self::FolderEndsWith(ending) => {
                name.ends_with(ending.as_bytes()) && entry.meta.kind == Kind::Dir
            }
        }
    }
}

pub fn holds_any(listing: &[DirEntryMeta], names: &[FileName]) -> bool {
    listing
        .iter()
        .any(|entry| names.iter().any(|name| name.describes(entry)))
}

pub fn holds_each(listing: &[DirEntryMeta], names: &[FileName]) -> bool {
    names
        .iter()
        .all(|name| listing.iter().any(|entry| name.describes(entry)))
}

pub fn holds_file(listing: &[DirEntryMeta], name: &'static str) -> bool {
    holds_any(listing, &[FileName::Is(name)])
}
