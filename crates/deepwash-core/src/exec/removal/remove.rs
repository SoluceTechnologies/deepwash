use std::path::Path;

use super::RemovalError;
use super::descent::empty_folder;
#[cfg(test)]
use super::race::{Step, reach};
use super::system::OpenItem;
use crate::model::{FileIdentity, Method, Target};
use crate::platform::Kind;
use crate::safety::{Cleared, Refusal, explain_read_error};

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
            let item = open_same_item(path, identity)?;
            remove_open_item(item, path, *method)
        }
    }
}

fn open_same_item(path: &Path, identity: &FileIdentity) -> Result<OpenItem, Refusal> {
    #[cfg(test)]
    reach(Step::OpeningItem);
    let item = OpenItem::open(path).map_err(|source| explain_read_error(path, source))?;
    if item.meta().identity == *identity {
        Ok(item)
    } else {
        Err(Refusal::Replaced {
            path: path.to_path_buf(),
        })
    }
}

fn remove_open_item(item: OpenItem, path: &Path, method: Method) -> Result<(), RemovalError> {
    let keeps_folder = method == Method::EmptyContents;
    let is_folder = item.meta().kind == Kind::Dir;
    let untouched = |source| RemovalError::NotRemoved {
        item: path.to_path_buf(),
        source,
    };
    item.check_may_be_removed(keeps_folder).map_err(untouched)?;
    let has_removed = if is_folder {
        let folders = item.open_folders().map_err(untouched)?;
        empty_folder(folders).map_err(|obstacle| {
            if obstacle.has_removed {
                RemovalError::PartlyRemoved {
                    item: path.to_path_buf(),
                    place: path.join(obstacle.place),
                    source: obstacle.source,
                }
            } else {
                untouched(obstacle.source)
            }
        })?
    } else {
        false
    };
    if keeps_folder {
        return Ok(());
    }
    #[cfg(test)]
    reach(Step::RemovingItem);
    item.remove().map_err(|source| {
        if has_removed {
            RemovalError::PartlyRemoved {
                item: path.to_path_buf(),
                place: path.to_path_buf(),
                source,
            }
        } else {
            untouched(source)
        }
    })
}
