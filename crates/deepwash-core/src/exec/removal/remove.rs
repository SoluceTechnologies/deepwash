use std::path::Path;

use super::RemovalError;
use super::descent::{Obstacle, empty_folder};
#[cfg(test)]
use super::race::{Step, reach};
use super::system::OpenItem;
use crate::model::{FileIdentity, Target};
use crate::platform::Kind;
use crate::safety::{Cleared, Refusal};

pub fn remove_path(cleared: Cleared) -> Result<(), RemovalError> {
    match cleared.target() {
        Target::Docker { id, .. } => Err(Refusal::WrongTarget { label: id.clone() }.into()),
        Target::Path { path, identity, .. } => {
            let item = open_same_item(path, identity)?;
            remove_open_item(item, &cleared)
                .map_err(|obstacle| RemovalError::from_obstacle(path, obstacle))
        }
    }
}

fn open_same_item(path: &Path, identity: &FileIdentity) -> Result<OpenItem, Refusal> {
    #[cfg(test)]
    reach(Step::OpeningItem);
    let item = OpenItem::open(path)?;
    if item.meta().identity == *identity {
        Ok(item)
    } else {
        Err(Refusal::Replaced {
            path: path.to_path_buf(),
        })
    }
}

fn remove_open_item(item: OpenItem, cleared: &Cleared) -> Result<(), Obstacle> {
    item.check_may_be_removed()
        .map_err(|source| Obstacle::at_the_item(source, false))?;
    let has_removed = match item.meta().kind {
        Kind::Dir => {
            let folders = item
                .open_folders()
                .map_err(|source| Obstacle::at_the_item(source, false))?;
            empty_folder(folders, &|name| cleared.protects(name))?
        }
        Kind::File | Kind::Symlink | Kind::Other => false,
    };
    #[cfg(test)]
    reach(Step::RemovingItem);
    item.remove()
        .map_err(|source| Obstacle::at_the_item(source, has_removed))
}
