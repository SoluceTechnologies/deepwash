use std::io;
use std::path::{Path, PathBuf};

use crate::safety::Refusal;
use crate::sanitize::clean_text;

#[derive(Debug, thiserror::Error)]
pub enum RemovalError {
    #[error(transparent)]
    Refused(#[from] Refusal),
    #[error(
        "'{}' cannot be removed: {source}. Nothing was removed. Check its permissions and those of its folder, and that no program uses it",
        show(.item)
    )]
    NotRemoved { item: PathBuf, source: io::Error },
    #[error(
        "part of '{}' is gone, but '{}' cannot be removed: {source}. Check its permissions and that no program uses it, then scan again",
        show(.item),
        show(.place)
    )]
    PartlyRemoved {
        item: PathBuf,
        place: PathBuf,
        source: io::Error,
    },
}

fn show(path: &Path) -> String {
    clean_text(path.as_os_str())
}
