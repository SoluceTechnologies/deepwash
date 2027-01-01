use std::path::PathBuf;

use deepwash_core::model::FileIdentity;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sight {
    pub top: (u16, u16),
    pub first_row: usize,
}

#[derive(Debug, PartialEq, Eq)]
pub struct DrawnRow {
    pub row: usize,
    pub path: PathBuf,
    pub identity: Option<FileIdentity>,
}

#[derive(Debug, Default)]
pub struct Drawing {
    pub sight: Option<Sight>,
    pub rows: Vec<DrawnRow>,
}
