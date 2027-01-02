use std::fmt::{self, Debug, Formatter};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::disk_place::DiskIdentity;
use super::link_chain::{follow_links, read_target_on_disk};
use crate::platform::{ServedMount, metadata};

pub(super) type ServedMountsReader = Arc<dyn Fn() -> io::Result<Vec<ServedMount>> + Send + Sync>;

pub(super) struct ServedMounts {
    read: ServedMountsReader,
    when_opened: Vec<ServedMount>,
}

pub(super) struct UnaskedMount {
    mount: ServedMount,
    read: ServedMountsReader,
}

pub(super) struct WayToAMount {
    pub links: Vec<PathBuf>,
    pub mount: UnaskedMount,
}

impl ServedMounts {
    pub fn read(read: ServedMountsReader) -> Self {
        Self {
            when_opened: read().unwrap_or_default(),
            read,
        }
    }

    pub fn find_way_to(&self, path: &Path) -> Option<WayToAMount> {
        if self.when_opened.is_empty() {
            return None;
        }
        let way = follow_links(path, &|entered| {
            if self.find_at(entered).is_some() {
                Ok(None)
            } else if self.hold(entered) {
                Err(io::ErrorKind::CrossesDevices.into())
            } else {
                read_target_on_disk(entered)
            }
        });
        let way = way.ok()?;
        let mount = self.find_at(&way.real_place)?;
        let is_still_there = (self.read)().is_ok_and(|now| now.contains(mount));
        if !is_still_there || self.hold(mount.place.parent()?) {
            return None;
        }
        Some(WayToAMount {
            links: way.links,
            mount: UnaskedMount {
                mount: mount.clone(),
                read: Arc::clone(&self.read),
            },
        })
    }

    fn find_at(&self, place: &Path) -> Option<&ServedMount> {
        let mut mounts = self.when_opened.iter();
        mounts.find(|mount| mount.place == place)
    }

    fn hold(&self, place: &Path) -> bool {
        let mut mounts = self.when_opened.iter();
        mounts.any(|mount| place.starts_with(&mount.place))
    }
}

impl UnaskedMount {
    pub fn place(&self) -> &Path {
        &self.mount.place
    }

    pub fn device(&self) -> u64 {
        self.mount.device
    }

    pub fn ask(&self) -> Option<DiskIdentity> {
        let found = metadata(&self.mount.place).ok()?;
        let is_still_there = (self.read)().ok()?.contains(&self.mount);
        let is_from_the_mount = found.identity.volume == self.mount.device;
        (is_still_there && is_from_the_mount).then(|| found.identity.into())
    }
}

impl Debug for UnaskedMount {
    fn fmt(&self, formatter: &mut Formatter) -> fmt::Result {
        self.mount.fmt(formatter)
    }
}
