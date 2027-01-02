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
        Target::Owner { command, .. } => Err(Refusal::WrongTarget {
            label: command.name().into(),
        }
        .into()),
        Target::Report { .. } => Err(Refusal::WrongTarget {
            label: "a report".into(),
        }
        .into()),
        Target::Path {
            path,
            identity,
            method,
            ..
        } => {
            let remove = match method {
                Method::Delete => remove_open_item,
                Method::EmptyContents => empty_open_item,
                Method::Trash => {
                    return Err(Refusal::WrongTarget {
                        label: path.display().to_string(),
                    }
                    .into());
                }
            };
            let item = open_same_item(path, identity)?;
            remove(item, &cleared).map_err(|obstacle| RemovalError::from_obstacle(path, obstacle))
        }
    }
}

pub fn open_same_item(path: &Path, identity: &FileIdentity) -> Result<OpenItem, Refusal> {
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
        Kind::Dir => remove_contents(&item, cleared)?,
        Kind::File | Kind::Symlink | Kind::Other => false,
    };
    #[cfg(test)]
    reach(Step::RemovingItem);
    item.remove()
        .map_err(|source| Obstacle::at_the_item(source, has_removed))
}

fn empty_open_item(item: OpenItem, cleared: &Cleared) -> Result<(), Obstacle> {
    item.check_may_be_emptied()
        .map_err(|source| Obstacle::at_the_item(source, false))?;
    remove_contents(&item, cleared).map(|_| ())
}

fn remove_contents(item: &OpenItem, cleared: &Cleared) -> Result<bool, Obstacle> {
    let folders = item
        .open_folders()
        .map_err(|source| Obstacle::at_the_item(source, false))?;
    empty_folder(folders, &|name| cleared.protects(name))
}
