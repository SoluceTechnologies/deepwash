use std::io;
use std::path::Path;

use crate::model::FileIdentity;
use crate::platform::{Meta, metadata};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct DiskIdentity {
    volume: u64,
    file: u128,
}

impl From<FileIdentity> for DiskIdentity {
    fn from(identity: FileIdentity) -> Self {
        Self {
            volume: identity.volume,
            file: identity.file,
        }
    }
}

#[derive(Debug)]
pub(super) struct DiskPlace {
    pub own: DiskIdentity,
    pub folders_above: Vec<DiskIdentity>,
}

impl DiskPlace {
    pub fn touches(&self, device: u64) -> bool {
        let mut folders = self.folders_above.iter().chain([&self.own]);
        folders.any(|folder| folder.volume == device)
    }

    pub fn observe(path: &Path, meta: &Meta) -> io::Result<Self> {
        Ok(Self {
            own: meta.identity.into(),
            folders_above: path
                .ancestors()
                .skip(1)
                .map(|folder| Ok(metadata(folder)?.identity.into()))
                .collect::<io::Result<_>>()?,
        })
    }
}
