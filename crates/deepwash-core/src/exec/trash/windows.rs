mod bin;
mod shell;
mod sink;

use std::io;
use std::mem;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

pub(in crate::exec) use self::bin::empty_recycle_bin;
use self::shell::{recycle, run_with_the_shell};
use self::sink::Seen;
use super::account::find_home_of_the_account;
use super::{TrashError, show};
use crate::exec::removal::open_same_item;
#[cfg(test)]
use crate::exec::removal::race::{Step, reach};
use crate::model::FileIdentity;
use crate::platform::{Dirs, find_recycle_bin, is_on_a_fixed_disk, metadata};
use crate::safety::Refusal;
use crate::scan::locking::lock;

const LONGEST_PATH_OF_THE_SHELL: usize = 259;

pub(super) fn locate(dirs: &Dirs) -> Result<PathBuf, String> {
    let home = find_home_of_the_account(dirs)?;
    find_recycle_bin(&home)
        .ok_or_else(|| "your home folder is not on a disk of this computer".into())
}

pub(super) fn check(trash: &Path, path: &Path, _identity: &FileIdentity) -> Result<(), TrashError> {
    if !is_on_a_fixed_disk(path) {
        return Err(TrashError::OtherFilesystem {
            item: path.to_path_buf(),
            trash: trash.to_path_buf(),
        });
    }
    write_for_the_shell(path).map(drop)
}

pub(super) fn move_there(
    trash: &Path,
    path: &Path,
    identity: &FileIdentity,
) -> Result<PathBuf, TrashError> {
    check(trash, path, identity)?;
    let shown = write_for_the_shell(path)?;
    drop(open_same_item(path, identity)?);
    #[cfg(test)]
    reach(Step::MovingToTrash);
    let seen = Arc::new(Mutex::new(Seen::Nothing));
    let outcome = run_with_the_shell(|| recycle(&shown, path, *identity, &seen));
    let seen = mem::take(&mut *lock(&seen));
    explain(path, identity, seen, outcome.flatten())
}

fn write_for_the_shell(path: &Path) -> Result<String, TrashError> {
    let text = path.to_str().ok_or_else(|| {
        TrashError::refuse(
            path,
            "Windows cannot name it exactly. Rename it, then scan again",
        )
    })?;
    if text.encode_utf16().count() > LONGEST_PATH_OF_THE_SHELL || text.starts_with(r"\\") {
        let reason = "its path is too long for the Recycle Bin. Shorten it, then scan again";
        return Err(TrashError::refuse(path, reason));
    }
    Ok(text.to_string())
}

fn explain(
    path: &Path,
    identity: &FileIdentity,
    seen: Seen,
    outcome: io::Result<()>,
) -> Result<PathBuf, TrashError> {
    let unclear = |reason: String| TrashError::Unclear {
        item: path.to_path_buf(),
        reason,
    };
    match seen {
        Seen::Arrived(place) => match metadata(&place) {
            Ok(found) if found.identity == *identity => Ok(place),
            _ => Err(unclear(format!(
                "something else took its place at the last moment, and that is now in the Recycle Bin as '{}'. Look at both places",
                show(&place)
            ))),
        },
        Seen::WouldBeDestroyed => Err(TrashError::refuse(
            path,
            "Windows would remove it for good instead of moving it to the Recycle Bin. It may be too large for it, or the Recycle Bin of this disk is turned off",
        )),
        Seen::Replaced => Err(Refusal::Replaced {
            path: path.to_path_buf(),
        }
        .into()),
        Seen::Destroyed => Err(unclear(
            "Windows announced that it would go to the Recycle Bin, and did not put it there. Look in the Recycle Bin, and report this".into(),
        )),
        Seen::Started if !path.exists() => Err(unclear(
            "Windows did not say what became of it. Look in the Recycle Bin".into(),
        )),
        Seen::Started | Seen::Nothing => Err(TrashError::left_there(
            path,
            outcome.err().unwrap_or_else(|| io::Error::other("Windows did not move it")),
        )),
    }
}
