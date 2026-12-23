use std::path::Path;

use super::RemovalError;
use super::descent::{Obstacle, empty_folder};
#[cfg(test)]
use super::race::{Step, reach};
use super::system::OpenItem;
use crate::model::{FileIdentity, Method, Target};
use crate::platform::Kind;
use crate::safety::{Cleared, Refusal};

pub fn remove_path(cleared: Cleared) -> Result<(), RemovalError> {
    match cleared.target() {
        Target::Docker { id, .. } => Err(Refusal::WrongTarget { label: id.clone() }.into()),
        Target::Path {
            path,
            method: Method::Trash,
            ..
        } => Err(Refusal::NoTrash { path: path.clone() }.into()),
        Target::Path {
            path,
            identity,
            method,
            ..
        } => {
            let item = open_same_item(path, identity, *method == Method::EmptyContents)?;
            remove_open_item(item, *method, &cleared)
                .map_err(|obstacle| RemovalError::from_obstacle(path, obstacle))
        }
    }
}

fn open_same_item(
    path: &Path,
    identity: &FileIdentity,
    keeps_folder: bool,
) -> Result<OpenItem, Refusal> {
    #[cfg(test)]
    reach(Step::OpeningItem);
    let item = OpenItem::open(path, keeps_folder)?;
    if item.meta().identity == *identity {
        Ok(item)
    } else {
        Err(Refusal::Replaced {
            path: path.to_path_buf(),
        })
    }
}

fn remove_open_item(item: OpenItem, method: Method, cleared: &Cleared) -> Result<(), Obstacle> {
    let keeps_folder = method == Method::EmptyContents;
    item.check_may_be_removed(keeps_folder)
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
    if keeps_folder {
        return Ok(());
    }
    #[cfg(test)]
    reach(Step::RemovingItem);
    item.remove()
        .map_err(|source| Obstacle::at_the_item(source, has_removed))
}
