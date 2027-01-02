use std::path::Path;

use super::Refusal;
use super::location::Location;
use crate::model::{Item, Method, State};
use crate::platform::{Kind, Meta};

pub(super) fn check_owner(path: &Path, meta: &Meta) -> Result<(), Refusal> {
    let path = path.to_path_buf();
    match meta.owner_is_me {
        Some(true) => Ok(()),
        Some(false) => Err(Refusal::NotOwner { path }),
        None => Err(Refusal::UndeterminedOwner { path }),
    }
}

pub(super) fn refuse_target(item: &Item) -> Refusal {
    Refusal::WrongTarget {
        label: item.label.clone(),
    }
}

pub(super) fn check_is_available(item: &Item) -> Result<(), Refusal> {
    match &item.state {
        State::Available => Ok(()),
        State::Protected(reason) | State::Skipped(reason) => Err(Refusal::NotAvailable {
            label: item.label.clone(),
            reason: reason.text.clone(),
        }),
    }
}

pub(super) fn check_is_inside_root(path: &Path, root: &Path) -> Result<(), Refusal> {
    if is_strictly_inside(path, root) {
        return Ok(());
    }
    Err(Refusal::OutsideRoot {
        path: path.to_path_buf(),
        root: root.to_path_buf(),
    })
}

pub(super) fn is_strictly_inside(path: &Path, folder: &Path) -> bool {
    path != folder && path.starts_with(folder)
}

pub(super) fn check_kind(location: &Location, method: Method) -> Result<(), Refusal> {
    let path = location.path.clone();
    match location.meta.kind {
        Kind::Other => Err(Refusal::UnknownKind { path }),
        Kind::File | Kind::Symlink if method == Method::EmptyContents => {
            Err(Refusal::NotAFolder { path })
        }
        Kind::File | Kind::Symlink | Kind::Dir => Ok(()),
    }
}
