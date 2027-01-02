use std::io;
use std::path::Path;

pub fn free_space(path: &Path) -> io::Result<u64> {
    let [free_blocks, _, block_bytes] = ask_filesystem(path)?;
    Ok(free_blocks.saturating_mul(block_bytes))
}

pub fn total_space(path: &Path) -> io::Result<u64> {
    let [_, blocks, block_bytes] = ask_filesystem(path)?;
    Ok(blocks.saturating_mul(block_bytes))
}

#[cfg(target_os = "macos")]
fn ask_filesystem(path: &Path) -> io::Result<[u64; 3]> {
    let filesystem = rustix::fs::statfs(path)?;
    let block_bytes = u64::from(filesystem.f_bsize);
    Ok([filesystem.f_bavail, filesystem.f_blocks, block_bytes])
}

#[cfg(not(target_os = "macos"))]
fn ask_filesystem(path: &Path) -> io::Result<[u64; 3]> {
    let filesystem = rustix::fs::statvfs(path)?;
    Ok([
        filesystem.f_bavail,
        filesystem.f_blocks,
        filesystem.f_frsize,
    ])
}

#[cfg(test)]
mod tests;
