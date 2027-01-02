use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::model::CancelToken;
use crate::platform::{Meta, Mounts};
use crate::providers::caches::surroundings::{Disk, EachEntry, RealDisk};

const REFUSED_BY_MACOS: i32 = 1;

#[derive(Default)]
pub struct MadeUpDisk {
    pub hidden_by_macos: Vec<PathBuf>,
    pub denied: Vec<PathBuf>,
    pub has_no_full_access: bool,
    pub cancels_after: Option<(usize, CancelToken)>,
    pub looked_at: Mutex<Vec<PathBuf>>,
    pub listed: Mutex<Vec<PathBuf>>,
}

impl MadeUpDisk {
    fn look_at(&self, path: &Path) -> io::Result<()> {
        let mut looked_at = self.looked_at.lock().unwrap();
        looked_at.push(path.to_path_buf());
        if let Some((count, cancel)) = &self.cancels_after
            && looked_at.len() >= *count
        {
            cancel.cancel();
        }
        let holds = |folders: &[PathBuf]| folders.iter().any(|folder| path.starts_with(folder));
        if holds(&self.hidden_by_macos) {
            return Err(io::Error::from_raw_os_error(REFUSED_BY_MACOS));
        }
        if holds(&self.denied) {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        Ok(())
    }
}

impl Disk for MadeUpDisk {
    fn describe(&self, path: &Path) -> io::Result<Meta> {
        self.look_at(path)?;
        RealDisk.describe(path)
    }

    fn list(&self, folder: &Path, mounts: &Mounts, each: EachEntry) -> io::Result<()> {
        self.look_at(folder)?;
        self.listed.lock().unwrap().push(folder.to_path_buf());
        RealDisk.list(folder, mounts, each)
    }

    fn resolve(&self, path: &Path) -> io::Result<PathBuf> {
        self.look_at(path)?;
        let real_path = RealDisk.resolve(path)?;
        self.look_at(&real_path)?;
        Ok(real_path)
    }

    fn read_link(&self, link: &Path) -> io::Result<PathBuf> {
        self.look_at(link)?;
        RealDisk.read_link(link)
    }

    fn can_open(&self, _file: &Path) -> bool {
        !self.has_no_full_access
    }
}
