use crate::platform::{DirEntryMeta, Kind};

#[derive(Debug)]
pub enum FileName {
    Is(&'static str),
    EndsWith(&'static str),
    FolderEndsWith(&'static str),
}

impl FileName {
    pub fn names(&self, entry: &DirEntryMeta) -> bool {
        let name = entry.name.as_encoded_bytes();
        match self {
            Self::Is(expected) => name == expected.as_bytes(),
            Self::EndsWith(ending) | Self::FolderEndsWith(ending) => {
                name.ends_with(ending.as_bytes())
            }
        }
    }

    fn describes(&self, entry: &DirEntryMeta) -> bool {
        let kind = match self {
            Self::Is(_) | Self::EndsWith(_) => Kind::File,
            Self::FolderEndsWith(_) => Kind::Dir,
        };
        entry.meta.kind == kind && self.names(entry)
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
