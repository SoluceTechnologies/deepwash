use std::ffi::{OsStr, OsString};
use std::fs::File;
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

use rustix::fs::{
    Access, AtFlags, CWD, Dir, FileType, Mode, OFlags, accessat, fchmod, fstat, openat, statat,
    unlinkat,
};
use rustix::io::Errno;

use super::descent::Entry;
use crate::model::FileIdentity;
use crate::platform::{Kind, Meta, describe_open_file};

const THIS_FOLDER: &str = ".";
const FOLDER_ABOVE: &str = "..";

const FOLDER: OFlags = OFlags::RDONLY
    .union(OFlags::DIRECTORY)
    .union(OFlags::NOFOLLOW)
    .union(OFlags::CLOEXEC);

#[cfg(target_os = "linux")]
const ANY_ENTRY: OFlags = OFlags::PATH.union(OFlags::NOFOLLOW).union(OFlags::CLOEXEC);
#[cfg(target_os = "macos")]
const ANY_ENTRY: OFlags = OFlags::SYMLINK
    .union(OFlags::NONBLOCK)
    .union(OFlags::CLOEXEC);

pub struct OpenItem {
    holder: File,
    name: OsString,
    item: File,
    meta: Meta,
}

impl OpenItem {
    pub fn open(path: &Path) -> io::Result<Self> {
        let (Some(parent), Some(name)) = (path.parent(), path.file_name()) else {
            return Err(io::ErrorKind::InvalidInput.into());
        };
        let holder = open_entry(CWD, parent.as_os_str(), FOLDER.difference(OFlags::NOFOLLOW))?;
        let item = open_entry(&holder, name, ANY_ENTRY)?;
        Ok(Self {
            meta: describe_open_file(&item)?,
            holder,
            name: name.to_os_string(),
            item,
        })
    }

    pub fn meta(&self) -> &Meta {
        &self.meta
    }

    pub fn check_may_be_removed(&self, keeps_folder: bool) -> io::Result<()> {
        let losing_folder = if keeps_folder {
            &self.item
        } else {
            &self.holder
        };
        let needed = Access::WRITE_OK | Access::EXEC_OK;
        Ok(accessat(
            losing_folder,
            THIS_FOLDER,
            needed,
            AtFlags::empty(),
        )?)
    }

    pub fn open_folders(&self) -> io::Result<OpenFolders> {
        Ok(OpenFolders {
            current: open_entry(&self.item, OsStr::new(THIS_FOLDER), FOLDER)?,
            identities: vec![self.meta.identity],
            volume: self.meta.identity.volume,
        })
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
        let subfolder = match open_entry(&self.current, name, FOLDER) {
            Ok(subfolder) => subfolder,
            Err(Errno::NOTDIR | Errno::LOOP) => return Ok(false),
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

    pub fn remove_file(&self, name: &OsStr) -> io::Result<()> {
        self.remove_entry(name, false)
    }

    pub fn leave_and_remove(&mut self, name: &OsStr) -> io::Result<()> {
        let above = self
            .retry_with_permission(|folder| open_entry(folder, OsStr::new(FOLDER_ABOVE), FOLDER))?;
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

fn open_entry(folder: impl std::os::fd::AsFd, name: &OsStr, flags: OFlags) -> Result<File, Errno> {
    openat(folder, name, flags, Mode::empty()).map(File::from)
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
