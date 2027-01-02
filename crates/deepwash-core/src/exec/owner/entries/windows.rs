use std::path::{Path, PathBuf};

use super::search::is_old_enough;
use crate::exec::OpenItem;
use crate::exec::owner::system_program::SystemPrograms;
use crate::exec::owner::{OwnerError, OwnerTools};
use crate::model::{FileIdentity, Size};
use crate::platform::{Kind, is_a_file_of_the_system, metadata};

const CHANGED: &str = "it is no longer what the scan found. Scan again";
const NO_RIGHTS: &str = "it needs the rights of the administrator. Open a terminal as administrator, then start Deepwash there";

pub(super) fn identify_what_only_the_administrator_holds(
    path: &Path,
    _programs: &SystemPrograms,
) -> Option<FileIdentity> {
    let found = metadata(path).ok()?;
    let newest = found.modified.max(found.identity.created?);
    let is_alone = found.kind == Kind::File && found.links == Some(1);
    (is_alone && is_old_enough(newest) && is_a_file_of_the_system(path)).then_some(found.identity)
}

impl OwnerTools {
    #[allow(
        clippy::unused_self,
        reason = "owners are compared on the other systems"
    )]
    pub(super) fn find_what_others_can_replace(&self, _place: &Path) -> Option<PathBuf> {
        None
    }
}

pub(in crate::exec::owner) fn remove_here(
    tools: &OwnerTools,
    path: &Path,
    values: &[String],
) -> Result<Size, OwnerError> {
    let refuse = |reason: &str| OwnerError::EntryLeftWhole(reason.into());
    if !tools.is_administrator {
        return Err(refuse(NO_RIGHTS));
    }
    let (Some(place), [name, fingerprint]) = (path.parent(), values) else {
        return Err(OwnerError::Changed);
    };
    tools
        .open_place(place)
        .map_err(OwnerError::EntryLeftWhole)?;
    let item =
        OpenItem::open_when_nobody_uses_it(path).map_err(|refusal| refuse(&refusal.to_string()))?;
    let entry = tools.examine(place, name.clone());
    let entry = entry.filter(|entry| entry.fingerprint == *fingerprint);
    if entry.is_none_or(|entry| entry.identity != item.meta().identity) {
        return Err(refuse(CHANGED));
    }
    let size = item.meta().allocated.map_or(Size::Unknown, Size::Exact);
    item.remove()
        .map_err(|error| refuse(&format!("'{}' cannot be removed: {error}", path.display())))?;
    Ok(size)
}
