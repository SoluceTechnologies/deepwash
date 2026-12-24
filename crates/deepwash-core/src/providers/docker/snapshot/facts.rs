use std::time::SystemTime;

use crate::model::Size;
use crate::providers::docker::Endpoint;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    pub endpoint: Endpoint,
    pub containers: Vec<ContainerInfo>,
    pub images: Vec<ImageInfo>,
    pub volumes: Vec<VolumeInfo>,
    pub networks: Vec<NetworkInfo>,
    pub cache: Option<Vec<CacheInfo>>,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum InUse {
    No,
    Unknown,
    Yes,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ContainerState {
    Created,
    Running,
    Paused,
    Restarting,
    Removing,
    Exited,
    Dead,
    Unknown,
}

impl ContainerState {
    pub fn has_ended(self) -> bool {
        matches!(self, Self::Exited | Self::Dead)
    }

    pub fn choose_the_one_that_protects(self, other: Self) -> Self {
        if other.rank_protection() > self.rank_protection() {
            other
        } else {
            self
        }
    }

    fn rank_protection(self) -> u8 {
        match self {
            Self::Exited => 0,
            Self::Created => 1,
            Self::Dead => 2,
            Self::Unknown => 3,
            Self::Running | Self::Paused | Self::Restarting | Self::Removing => 4,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContainerInfo {
    pub id: String,
    pub name: String,
    pub image: Option<String>,
    pub image_id: Option<String>,
    pub state: ContainerState,
    pub finished_at: Option<SystemTime>,
    pub writable_bytes: Size,
    pub volumes: Option<Vec<String>>,
    pub mounted_images: Option<Vec<MountedImage>>,
    pub networks: Option<Vec<String>>,
    pub compose_project: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct MountedImage {
    pub name: String,
    pub id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageInfo {
    pub id: String,
    pub tags: Vec<String>,
    pub dangling: bool,
    pub in_use: InUse,
    pub used_elsewhere: InUse,
    pub size: Size,
    pub shared: Size,
    pub created: Option<SystemTime>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VolumeInfo {
    pub name: String,
    pub folder: Option<String>,
    pub anonymous: bool,
    pub in_use: InUse,
    pub used_elsewhere: InUse,
    pub size: Size,
    pub created: Option<String>,
    pub created_at: Option<SystemTime>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NetworkInfo {
    pub id: String,
    pub name: String,
    pub builtin: bool,
    pub in_use: InUse,
    pub used_elsewhere: InUse,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CacheInfo {
    pub id: String,
    pub size: Size,
    pub in_use: bool,
    pub shared: bool,
    pub last_used: Option<SystemTime>,
    pub created: Option<SystemTime>,
}

pub fn read_size(bytes: Option<i64>) -> Size {
    let known = bytes.and_then(|bytes| u64::try_from(bytes).ok());
    known.map_or(Size::Unknown, Size::Exact)
}

pub fn keep_filled(text: Option<String>) -> Option<String> {
    text.filter(|text| !text.is_empty())
}
