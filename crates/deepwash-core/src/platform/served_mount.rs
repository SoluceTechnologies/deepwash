use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ServedMount {
    pub place: PathBuf,
    pub device: u64,
    pub identity: [Vec<u8>; 3],
}

#[cfg(not(target_os = "linux"))]
pub(crate) fn read_served_mounts() -> std::io::Result<Vec<ServedMount>> {
    Ok(Vec::new())
}
