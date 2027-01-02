use std::ffi::{OsStr, OsString};
use std::fs::File;
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

use rustix::fs::{
    Access, AtFlags, CWD, Dir, FileType, Mode, OFlags, SeekFrom, accessat, fchmod, fstat, openat,
    seek, statat, unlinkat,
};
#[cfg(target_os = "linux")]
use rustix::fs::{ResolveFlags, openat2};
use rustix::io::Errno;

use super::descent::Entry;
use crate::model::FileIdentity;
use crate::platform::{ANY_ENTRY, FOLDER, Kind, Meta, describe_open_file};
use crate::safety::{Refusal, explain_read_error};

const THIS_FOLDER: &str = ".";
const FOLDER_ABOVE: &str = "..";

pub struct OpenItem {
    holder: File,
    name: OsString,
    item: File,
    meta: Meta,
}

impl OpenItem {
    pub fn open(path: &Path) -> Result<Self, Refusal> {
        let explain = |source| explain_read_error(path, source);
        let (Some(parent), Some(name)) = (path.parent(), path.file_name()) else {
            return Err(explain(io::ErrorKind::InvalidInput.into()));
        };
        let through_links = FOLDER.difference(OFlags::NOFOLLOW);
        let holder = openat(CWD, parent, through_links, Mode::empty())
            .map(File::from)
            .map_err(|error| explain(error.into()))?;
        let item = open_on_same_mount(&holder, name, ANY_ENTRY)
            .map_err(|error| explain_refused_opening(path, error))?;
        Ok(Self {
            meta: describe_open_file(&item).map_err(explain)?,
            holder,
            name: name.to_os_string(),
            item,
        })
    }

    pub fn meta(&self) -> &Meta {
        &self.meta
    }

    pub fn check_may_be_removed(&self) -> io::Result<()> {
        check_may_be_changed(&self.holder)
    }

    pub fn check_may_be_emptied(&self) -> io::Result<()> {
        check_may_be_changed(&self.item)
    }

    pub fn open_folders(&self) -> io::Result<OpenFolders> {
        Ok(OpenFolders {
            current: open_on_same_mount(&self.item, OsStr::new(THIS_FOLDER), FOLDER)?,
            identities: vec![self.meta.identity],
            volume: self.meta.identity.volume,
        })
    }

    #[cfg(target_os = "linux")]
    pub fn holder(&self) -> &File {
        &self.holder
    }

    #[cfg(target_os = "linux")]
    pub fn name(&self) -> &OsStr {
        &self.name
    }

    pub fn remove(self) -> io::Result<()> {
        let is_folder = self.meta.kind == Kind::Dir;
        Ok(unlink(&self.holder, &self.name, is_folder)?)
    }
}

pub struct OpenFolders {
    current: File,
    identities: Vec<FileIdentity>,
    volume: u64,
}

impl OpenFolders {
    pub fn list(&self) -> io::Result<Vec<Entry>> {
        let mut entries = Vec::new();
        seek(&self.current, SeekFrom::Start(0))?;
        for entry in Dir::new(self.current.try_clone()?)? {
            let entry = entry?;
            let name = OsStr::from_bytes(entry.file_name().to_bytes());
            if name == THIS_FOLDER || name == FOLDER_ABOVE {
                continue;
            }
            entries.push(Entry {
                is_folder: self.is_folder(name, entry.file_type())?,
                name: name.to_os_string(),
            });
        }
        Ok(entries)
    }

    pub fn enter(&mut self, name: &OsStr) -> io::Result<bool> {
        let subfolder = match open_on_same_mount(&self.current, name, FOLDER) {
            Ok(subfolder) => subfolder,
            Err(Errno::NOTDIR | Errno::LOOP) => return Ok(false),
            Err(Errno::XDEV) => {
                return Err(io::Error::new(
                    io::ErrorKind::CrossesDevices,
                    "another filesystem is mounted there",
                ));
            }
            Err(error) => return Err(error.into()),
        };
        let identity = describe_open_file(&subfolder)?.identity;
        if identity.volume != self.volume {
            return Err(io::Error::new(
                io::ErrorKind::CrossesDevices,
                "it is on another filesystem",
            ));
        }
        self.identities.push(identity);
        self.current = subfolder;
        Ok(true)
    }

    pub fn may_hold_beside(&self, name: &OsStr) -> bool {
        let beside = Path::new(FOLDER_ABOVE).join(name);
        let found = statat(&self.current, &beside, AtFlags::SYMLINK_NOFOLLOW);
        !matches!(found, Err(Errno::NOENT))
    }

    pub fn remove_file(&self, name: &OsStr) -> io::Result<()> {
        self.remove_entry(name, false)
    }

    pub fn leave_and_remove(&mut self, name: &OsStr) -> io::Result<()> {
        let above = self.retry_with_permission(|folder| {
            open_on_same_mount(folder, OsStr::new(FOLDER_ABOVE), FOLDER)
        })?;
        self.identities.pop();
        if self.identities.last() != Some(&describe_open_file(&above)?.identity) {
            return Err(io::Error::other("it was moved while it was being removed"));
        }
        self.current = above;
        self.remove_entry(name, true)
    }

    fn remove_entry(&self, name: &OsStr, is_folder: bool) -> io::Result<()> {
        self.retry_with_permission(|folder| unlink(folder, name, is_folder))
    }

    fn retry_with_permission<Outcome>(
        &self,
        attempt: impl Fn(&File) -> Result<Outcome, Errno>,
    ) -> io::Result<Outcome> {
        match attempt(&self.current) {
            Err(Errno::ACCESS) => {
                allow_changes(&self.current)?;
                Ok(attempt(&self.current)?)
            }
            outcome => Ok(outcome?),
        }
    }

    fn is_folder(&self, name: &OsStr, listed: FileType) -> io::Result<bool> {
        if listed != FileType::Unknown {
            return Ok(listed == FileType::Directory);
        }
        let found = statat(&self.current, name, AtFlags::SYMLINK_NOFOLLOW)?;
        Ok(FileType::from_raw_mode(found.st_mode) == FileType::Directory)
    }
}

#[cfg(target_os = "linux")]
pub fn identify_in(folder: &File, name: &OsStr) -> io::Result<FileIdentity> {
    let found = open_on_same_mount(folder, name, ANY_ENTRY)?;
    Ok(describe_open_file(&found)?.identity)
}

#[cfg(target_os = "linux")]
fn open_on_same_mount(folder: &File, name: &OsStr, flags: OFlags) -> Result<File, Errno> {
    openat2(folder, name, flags, Mode::empty(), ResolveFlags::NO_XDEV).map(File::from)
}

#[cfg(target_os = "macos")]
fn open_on_same_mount(folder: &File, name: &OsStr, flags: OFlags) -> Result<File, Errno> {
    openat(folder, name, flags, Mode::empty()).map(File::from)
}

pub fn check_may_be_changed(folder: &File) -> io::Result<()> {
    let needed = Access::WRITE_OK | Access::EXEC_OK;
    Ok(accessat(folder, THIS_FOLDER, needed, AtFlags::empty())?)
}

fn explain_refused_opening(path: &Path, error: Errno) -> Refusal {
    let path = path.to_path_buf();
    match error {
        Errno::XDEV => Refusal::MountInside {
            mount: path.clone(),
            path,
        },
        Errno::NOSYS | Errno::PERM if cfg!(target_os = "linux") => {
            Refusal::NoMountProtection { path }
        }
        _ => explain_read_error(&path, error.into()),
    }
}

fn allow_changes(folder: &File) -> io::Result<()> {
    let mode = Mode::from_raw_mode(fstat(folder)?.st_mode);
    Ok(fchmod(folder, mode | Mode::RWXU)?)
}

#[allow(
    clippy::disallowed_methods,
    reason = "removes one name of a folder held open, reached from an item the gate has cleared"
)]
fn unlink(folder: &File, name: &OsStr, is_folder: bool) -> Result<(), Errno> {
    let flags = if is_folder {
        AtFlags::REMOVEDIR
    } else {
        AtFlags::empty()
    };
    unlinkat(folder, name, flags)
}

#[cfg(test)]
mod tests;
