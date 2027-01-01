use std::collections::VecDeque;
use std::ffi::OsString;
use std::fmt::{self, Display, Formatter};
use std::fs::{self, File};
use std::io::{self, ErrorKind, Read};
use std::path::{Path, PathBuf};

use crate::platform::Mounts;
use crate::sanitize::clean_text;

const MOST_LINKS: usize = 64;
const FOLDER_ABOVE: &str = "..";

pub(super) struct LocalPaths {
    mounts: Mounts,
}

#[derive(Debug)]
pub(super) enum NotLocal {
    OnServer(PathBuf),
    Missing,
    Unreadable(io::Error),
}

impl LocalPaths {
    pub fn new(mounts: Mounts) -> Self {
        Self { mounts }
    }

    pub fn resolve(&self, path: &Path) -> Result<PathBuf, NotLocal> {
        let mut real = PathBuf::new();
        let mut steps = list_steps(path);
        let mut link_count = 0;
        while let Some(step) = steps.pop_front() {
            if step == FOLDER_ABOVE {
                real.pop();
                continue;
            }
            let entered = real.join(step);
            if self.mounts.is_known_as_remote(&entered) {
                return Err(NotLocal::OnServer(entered));
            }
            if !fs::symlink_metadata(&entered)?.is_symlink() {
                real = entered;
                continue;
            }
            link_count += 1;
            if link_count > MOST_LINKS {
                return Err(io::Error::other("too many links lead to it").into());
            }
            for step in list_steps(&fs::read_link(&entered)?).into_iter().rev() {
                steps.push_front(step);
            }
        }
        Ok(real)
    }

    pub fn is_folder(&self, path: &Path) -> Result<bool, NotLocal> {
        Ok(fs::symlink_metadata(self.resolve(path)?)?.is_dir())
    }

    pub fn holds_something(&self, folder: &Path) -> Result<bool, NotLocal> {
        match self.list_folder(folder) {
            Err(NotLocal::Missing) => Ok(false),
            listing => Ok(!listing?.is_empty()),
        }
    }

    pub fn has_mount_below(&self, folder: &Path) -> bool {
        self.mounts.has_mount_below(folder)
    }

    pub fn read_start(&self, path: &Path, length: u64) -> Result<Vec<u8>, NotLocal> {
        let path = self.resolve(path)?;
        if !fs::symlink_metadata(&path)?.is_file() {
            return Err(io::Error::other("it is not a file").into());
        }
        let mut content = Vec::new();
        File::open(path)?.take(length).read_to_end(&mut content)?;
        Ok(content)
    }

    pub fn list_folder(&self, folder: &Path) -> Result<Vec<PathBuf>, NotLocal> {
        let entries = fs::read_dir(self.resolve(folder)?)?;
        let mut paths = entries
            .map(|entry| Ok(folder.join(entry?.file_name())))
            .collect::<io::Result<Vec<_>>>()?;
        paths.sort();
        Ok(paths)
    }
}

fn list_steps(path: &Path) -> VecDeque<OsString> {
    let components = path.components();
    components
        .map(|component| component.as_os_str().into())
        .collect()
}

impl NotLocal {
    pub fn explain(&self, path: &Path) -> Option<String> {
        let shown = clean_text(path.as_os_str());
        (!matches!(self, Self::Missing)).then(|| format!("'{shown}' {self}"))
    }
}

impl Display for NotLocal {
    fn fmt(&self, formatter: &mut Formatter) -> fmt::Result {
        match self {
            Self::OnServer(mount) => write!(
                formatter,
                "is on a server, mounted at '{}', which is never asked: it may not answer",
                clean_text(mount.as_os_str())
            ),
            Self::Missing => formatter.write_str("does not exist"),
            Self::Unreadable(error) => write!(formatter, "cannot be read: {error}"),
        }
    }
}

impl From<io::Error> for NotLocal {
    fn from(error: io::Error) -> Self {
        match error.kind() {
            ErrorKind::NotFound | ErrorKind::NotADirectory => Self::Missing,
            _ => Self::Unreadable(error),
        }
    }
}

#[cfg(all(test, unix))]
mod tests;
