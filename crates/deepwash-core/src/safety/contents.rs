use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use super::location::explain_read_error;
use super::volume_links::leads_to_a_volume;
use super::{Cleared, Gate, Overlap, Refusal};
use crate::model::{CancelToken, Method, Size, Target};
use crate::platform::{DirEntryMeta, Kind, make_path_literal, metadata};
use crate::scan::{Measured, Sight, Walker};

impl Gate {
    pub fn check_contents(&self, cleared: &Cleared, walker: &Walker) -> Result<Measured, Refusal> {
        let (path, identity, method) = match cleared.target() {
            Target::Path {
                path,
                identity,
                method,
                ..
            } => (path, identity, method),
            Target::Docker { id, .. } => return Err(Refusal::WrongTarget { label: id.clone() }),
            Target::Owner { command, .. } => {
                return Err(Refusal::WrongTarget {
                    label: command.name().into(),
                });
            }
            Target::Report { .. } => {
                return Err(Refusal::WrongTarget {
                    label: "a report".into(),
                });
            }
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
        let is_protected = |name: &OsStr| cleared.protects(name);
        let inspection = Inspection::new(path, identity.volume, &is_protected);
        let measured = walker.inspect(start, &mounts, &inspection.stop, &|folder, sight| {
            inspection.look(folder, sight);
        });
        match inspection.conclude() {
            Some(refusal) => Err(refusal),
            None if measured.size == Size::Unknown => Err(Refusal::Gone { path: path.clone() }),
            None => Ok(match method {
                Method::EmptyContents => measured.leave_out_the_folder(&found),
                Method::Delete | Method::Trash => measured,
            }),
        }
    }
}

pub(super) struct Inspection<'a> {
    item: &'a Path,
    volume: u64,
    is_protected: &'a (dyn Fn(&OsStr) -> bool + Sync),
    first_problem: OnceLock<Refusal>,
    stop: CancelToken,
}

impl<'a> Inspection<'a> {
    pub fn new(
        item: &'a Path,
        volume: u64,
        is_protected: &'a (dyn Fn(&OsStr) -> bool + Sync),
    ) -> Self {
        Self {
            item,
            volume,
            is_protected,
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
        if (self.is_protected)(&entry.name) {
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
            Kind::Dir if entry.meta.owner_is_me == Some(false) => {
                Some(Refusal::NotOwner { path: locate() })
            }
            Kind::Symlink if cfg!(windows) => self.find_mounted_volume(locate()),
            Kind::Other if cfg!(windows) => Some(Refusal::UnknownKind { path: locate() }),
            _ => None,
        }
    }

    fn find_mounted_volume(&self, link: PathBuf) -> Option<Refusal> {
        match leads_to_a_volume(fs::read_link(&link)) {
            Ok(false) => None,
            Ok(true) => Some(Refusal::MountInside {
                path: self.item.to_path_buf(),
                mount: link,
            }),
            Err(source) => Some(Refusal::Unreadable { path: link, source }),
        }
    }
}
