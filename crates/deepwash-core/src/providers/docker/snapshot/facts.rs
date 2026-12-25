use std::time::SystemTime;

pub use crate::model::InUse;
use crate::model::{LastRun, Size};
use crate::providers::docker::Endpoint;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    pub endpoint: Endpoint,
    pub engine_identity: Option<String>,
    pub objection: Option<String>,
    pub engine_time: Option<SystemTime>,
    pub containers: Vec<ContainerInfo>,
    pub images: Vec<ImageInfo>,
    pub volumes: Vec<VolumeInfo>,
    pub networks: Vec<NetworkInfo>,
    pub cache: Option<Vec<CacheInfo>>,
    pub unclear_containers: UnclearOfEachKind,
    pub notes: Vec<String>,
    pub is_incomplete: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct UnclearOfEachKind {
    pub images: UnclearContainers,
    pub volumes: UnclearContainers,
    pub networks: UnclearContainers,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct UnclearContainers {
    pub saying_too_little: usize,
    pub naming_something_unlisted: usize,
}

impl UnclearContainers {
    pub fn are_none(self) -> bool {
        self.saying_too_little == 0 && self.naming_something_unlisted == 0
    }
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

    pub fn describe_last_run(
        self,
        started: Option<SystemTime>,
        finished: Option<SystemTime>,
    ) -> LastRun {
        match self {
            Self::Created => LastRun::NeverStarted,
            _ => LastRun::Ended { started, finished },
        }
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
    pub started_at: Option<SystemTime>,
    pub finished_at: Option<SystemTime>,
    pub writable_bytes: Size,
    pub volumes: UsedNames<String>,
    pub mounted_images: UsedNames<MountedImage>,
    pub networks: UsedNames<String>,
    pub compose_project: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsedNames<Name> {
    pub known: Vec<Name>,
    pub may_be_more: bool,
}

impl<Name> UsedNames<Name> {
    pub fn nothing_known() -> Self {
        Self {
            known: Vec::new(),
            may_be_more: true,
        }
    }

    pub fn all(known: Vec<Name>) -> Self {
        Self {
            known,
            may_be_more: false,
        }
    }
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
    pub digest_names: Vec<String>,
    pub is_stored_by_digest: bool,
    pub digests: Vec<String>,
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
