use std::io;
use std::path::Path;

use rustix::fs::statvfs;

pub fn free_space(path: &Path) -> io::Result<u64> {
    let filesystem = statvfs(path)?;
    Ok(filesystem.f_bavail.saturating_mul(filesystem.f_frsize))
}

pub fn total_space(path: &Path) -> io::Result<u64> {
    let filesystem = statvfs(path)?;
    Ok(filesystem.f_blocks.saturating_mul(filesystem.f_frsize))
}
