use std::fs;
use std::io;
use std::os::unix::net::SocketAddr;
use std::path::{Path, PathBuf};

pub fn can_be_a_socket_address(path: &Path) -> bool {
    SocketAddr::from_pathname(path).is_ok()
}

pub fn resolve_path(path: &Path) -> io::Result<PathBuf> {
    #[cfg(test)]
    crate::platform::questions::note_question(path);
    let real_path = fs::canonicalize(path)?;
    #[cfg(test)]
    crate::platform::questions::note_question(&real_path);
    Ok(real_path)
}

pub fn make_path_literal(path: &Path) -> io::Result<PathBuf> {
    Ok(path.to_path_buf())
}
