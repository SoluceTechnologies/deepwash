use std::path::Path;
use std::sync::OnceLock;

use super::location::explain_read_error;
use super::protected::is_protected_name;
use super::{Cleared, Gate, Overlap, Refusal};
use crate::model::{CancelToken, Size, Target};
use crate::platform::{DirEntryMeta, Kind, make_path_literal, metadata};
use crate::scan::{Measured, Sight, Walker};

impl Gate {
    pub fn check_contents(&self, cleared: &Cleared, walker: &Walker) -> Result<Measured, Refusal> {
        let (path, identity) = match cleared.target() {
            Target::Path { path, identity, .. } => (path, identity),
            Target::Docker { id, .. } => return Err(Refusal::WrongTarget { label: id.clone() }),
        };
        let explain = |source| explain_read_error(path, source);
        let found = metadata(path).map_err(explain)?;
        if found.identity != *identity {
            return Err(Refusal::Replaced { path: path.clone() });
        }
        let mounts = self
            .load_mounts()
            .map_err(|source| Refusal::UnknownMounts {
                path: path.clone(),
                source,
            })?;
        let start = match found.kind {
            Kind::Dir => &make_path_literal(path).map_err(explain)?,
            _ => path,
        };
        let names = self.list_names_protected_inside(path);
        let inspection = Inspection::new(path, identity.volume, names);
        let measured = walker.inspect(start, &mounts, &inspection.stop, &|folder, sight| {
            inspection.look(folder, sight);
        });
        match inspection.conclude() {
            Some(refusal) => Err(refusal),
            None if measured.size == Size::Unknown => Err(Refusal::Gone { path: path.clone() }),
            None => Ok(measured),
        }
    }
}

pub(super) struct Inspection<'a> {
    item: &'a Path,
    volume: u64,
    protected_names: &'a [&'static str],
    first_problem: OnceLock<Refusal>,
    stop: CancelToken,
}

impl<'a> Inspection<'a> {
    pub fn new(item: &'a Path, volume: u64, protected_names: &'a [&'static str]) -> Self {
        Self {
            item,
            volume,
            protected_names,
            first_problem: OnceLock::new(),
            stop: CancelToken::new(),
        }
    }

    pub fn look(&self, folder: &Path, sight: Sight) {
        let problem = match sight {
            Sight::Entry(entry) => self.find_problem(folder, entry),
            Sight::MountPoint(name) => Some(Refusal::MountInside {
                path: self.item.to_path_buf(),
                mount: folder.join(name),
            }),
            Sight::Unreadable(source) => Some(Refusal::Unreadable {
                path: folder.to_path_buf(),
                source,
            }),
        };
        if let Some(refusal) = problem {
            let _ = self.first_problem.set(refusal);
            self.stop.cancel();
        }
    }

    pub fn conclude(self) -> Option<Refusal> {
        self.first_problem.into_inner()
    }

    fn find_problem(&self, folder: &Path, entry: &DirEntryMeta) -> Option<Refusal> {
        let locate = || folder.join(&entry.name);
        if is_protected_name(self.protected_names, &entry.name) {
            return Some(Refusal::Protected {
                path: self.item.to_path_buf(),
                folder: locate(),
                overlap: Overlap::Holds,
            });
        }
        match entry.meta.kind {
            Kind::Dir if entry.meta.identity.volume != self.volume => {
                Some(Refusal::OtherFilesystemInside {
                    path: self.item.to_path_buf(),
                    folder: locate(),
                })
            }
            Kind::Other if cfg!(windows) => Some(Refusal::UnknownKind { path: locate() }),
            _ => None,
        }
    }
}
