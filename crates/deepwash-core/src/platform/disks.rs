use std::io;
use std::path::{Path, PathBuf};

use super::{free_space, total_space};

#[derive(Debug, Clone)]
pub(crate) struct DiskMount {
    pub place: PathBuf,
    pub disk: String,
    pub is_remote: bool,
}

#[derive(Debug)]
pub(crate) struct DiskList {
    pub disks: Vec<DiskMount>,
    pub is_whole: bool,
}

impl DiskList {
    #[cfg(unix)]
    pub fn of_all(disks: Vec<DiskMount>) -> Self {
        let is_whole = true;
        Self { disks, is_whole }
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Space {
    pub total: u64,
    pub free: u64,
}

pub(crate) fn measure_space(place: &Path) -> io::Result<Space> {
    #[cfg(windows)]
    let _closed = super::windows::ErrorWindowsClosed::start();
    Ok(Space {
        total: total_space(place)?,
        free: free_space(place)?,
    })
}

#[cfg(any(unix, test))]
pub(super) fn mark_disks_behind_servers(disks: &mut [DiskMount], servers: &[PathBuf]) {
    for disk in disks {
        let mut servers = servers.iter();
        disk.is_remote |= servers.any(|server| disk.place.starts_with(server));
    }
}
