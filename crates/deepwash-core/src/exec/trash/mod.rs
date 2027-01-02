#[cfg(target_os = "macos")]
mod account;
#[cfg(unix)]
mod arrival;
mod error;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(windows)]
mod windows;

use std::env;
use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub(super) use self::error::TrashError;
use self::error::show;
#[cfg(target_os = "linux")]
use self::linux as system;
#[cfg(target_os = "macos")]
use self::macos as system;
#[cfg(windows)]
use self::windows as system;
use crate::model::{FileIdentity, Method, Target};
use crate::platform::{Dirs, normalize_for_comparison};
use crate::safety::{Cleared, Refusal, explain_an_only_copy, resolve_existing_part};
use crate::sanitize::clean_text;

const SANDBOX: &str = "DEEPWASH_SANDBOX";

pub fn explain_missing_trash(dirs: &Dirs) -> Option<String> {
    Trash::of_this_account(dirs).place.err()
}

#[derive(Debug, Clone)]
pub(crate) struct Trash {
    place: Result<PathBuf, String>,
}

impl Trash {
    pub fn of_this_account(dirs: &Dirs) -> Self {
        let sandbox = env::var_os(SANDBOX);
        Self {
            place: system::locate(dirs).and_then(|place| match sandbox {
                Some(sandbox) => check_sandbox(place, &sandbox),
                None => Ok(place),
            }),
        }
    }

    pub fn find_place(&self) -> Option<&Path> {
        self.place.as_deref().ok()
    }

    pub fn explain_why_it_stays(&self, path: &Path, identity: &FileIdentity) -> Option<String> {
        let trash = self.find_usable_place(path);
        let answer = trash.and_then(|trash| system::check(trash, path, identity));
        answer.err().map(|error| error.to_string())
    }

    pub(super) fn take(&self, cleared: &Cleared) -> Result<PathBuf, TrashError> {
        match cleared.target() {
            Target::Path {
                path,
                identity,
                method: Method::Trash,
                ..
            } => {
                let place = self.find_usable_place(path)?;
                refuse_only_copies(cleared, path)?;
                system::move_there(place, path, identity)
            }
            Target::Path { path, .. } => Err(refuse_target(&show(path))),
            Target::Docker { id, .. } => Err(refuse_target(id)),
            Target::Owner { command, .. } => Err(refuse_target(command.name())),
            Target::Report { shows_more } => Err(refuse_target(shows_more)),
        }
    }

    fn find_usable_place(&self, item: &Path) -> Result<&Path, TrashError> {
        let place = self.place.as_deref();
        let place = place.map_err(|reason| TrashError::refuse(item, reason))?;
        if is_at_or_below(place, item) {
            return Err(TrashError::refuse(
                item,
                "it is the Trash itself, or holds it",
            ));
        }
        if is_at_or_below(item, place) {
            return Err(TrashError::refuse(item, "it is already in the Trash"));
        }
        Ok(place)
    }
}

#[cfg(test)]
impl Trash {
    pub fn at(place: &Path) -> Self {
        Self {
            place: Ok(place.to_path_buf()),
        }
    }

    pub fn closed() -> Self {
        Self {
            place: Err("this test has no Trash".into()),
        }
    }

    pub fn made_up_in(home: &Path) -> Self {
        if cfg!(target_os = "linux") {
            Self::at(&home.join(".local/share/Trash"))
        } else {
            Self::closed()
        }
    }
}

fn refuse_only_copies(cleared: &Cleared, path: &Path) -> Result<(), TrashError> {
    if !cleared.watches_for_only_copies() || path.is_symlink() || !path.is_dir() {
        return Ok(());
    }
    let explain = |error: io::Error| TrashError::refuse(path, error.to_string());
    for entry in fs::read_dir(path).map_err(explain)? {
        let name = entry.map_err(explain)?.file_name();
        if cleared.may_be_an_only_copy(&name) {
            return Err(TrashError::refuse(path, explain_an_only_copy(&name)));
        }
    }
    Ok(())
}

fn refuse_target(label: &str) -> TrashError {
    let label = label.to_string();
    Refusal::WrongTarget { label }.into()
}

fn check_sandbox(place: PathBuf, sandbox: &OsStr) -> Result<PathBuf, String> {
    if is_at_or_below(&place, &resolve_existing_part(Path::new(sandbox))) {
        return Ok(place);
    }
    let sandbox = clean_text(sandbox);
    Err(format!(
        "the Trash is outside '{sandbox}', the only folder {SANDBOX} allows"
    ))
}

pub(super) fn is_at_or_below(path: &Path, folder: &Path) -> bool {
    normalize_for_comparison(path).starts_with(normalize_for_comparison(folder))
}

#[cfg(test)]
#[allow(
    clippy::disallowed_methods,
    reason = "tests move and create entries inside their own temporary folders"
)]
mod tests;
