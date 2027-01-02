use std::io;
use std::path::{Path, PathBuf};

use super::descent::Obstacle;
use crate::safety::Refusal;
use crate::sanitize::clean_text;

#[derive(Debug, thiserror::Error)]
pub enum RemovalError {
    #[error(transparent)]
    Refused(#[from] Refusal),
    #[error(
        "'{}' was left whole, because '{}' cannot be removed: {source}. Check its permissions and those of its folder, and that no program uses it",
        show(.item),
        show(.place)
    )]
    NotRemoved {
        item: PathBuf,
        place: PathBuf,
        source: io::Error,
    },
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

impl RemovalError {
    pub(super) fn from_obstacle(item: &Path, obstacle: Obstacle) -> Self {
        let Obstacle {
            place,
            source,
            has_removed,
        } = obstacle;
        let source = match source.downcast::<Refusal>() {
            Ok(refusal) => return Self::Refused(refusal),
            Err(source) => source,
        };
        let item = item.to_path_buf();
        let place = if place.as_os_str().is_empty() {
            item.clone()
        } else {
            item.join(place)
        };
        if has_removed {
            Self::PartlyRemoved {
                item,
                place,
                source,
            }
        } else {
            Self::NotRemoved {
                item,
                place,
                source,
            }
        }
    }
}

fn show(path: &Path) -> String {
    clean_text(path.as_os_str())
}
