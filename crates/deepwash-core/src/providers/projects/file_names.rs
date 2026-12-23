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

pub fn list_matching<'listing>(
    listing: &'listing [DirEntryMeta],
    names: &[FileName],
) -> impl Iterator<Item = &'listing DirEntryMeta> {
    let is_named = move |entry: &&DirEntryMeta| names.iter().any(|name| name.describes(entry));
    listing.iter().filter(is_named)
}

pub fn holds_any(listing: &[DirEntryMeta], names: &[FileName]) -> bool {
    list_matching(listing, names).next().is_some()
}

pub fn holds_each(listing: &[DirEntryMeta], names: &[FileName]) -> bool {
    names
        .iter()
        .all(|name| listing.iter().any(|entry| name.describes(entry)))
}

pub fn holds_file(listing: &[DirEntryMeta], name: &'static str) -> bool {
    holds_any(listing, &[FileName::Is(name)])
}
