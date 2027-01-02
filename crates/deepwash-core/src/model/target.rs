use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use super::{CacheLimit, ContainerConsent, InUse, Method};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FileIdentity {
    pub volume: u64,
    pub file: u128,
    pub created: Option<SystemTime>,
}

impl FileIdentity {
    pub(crate) const NEVER_ASKED: Self = Self {
        volume: 0,
        file: 0,
        created: None,
    };
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DockerKind {
    Container,
    Image,
    Network,
    Volume,
    BuildCache,
}

impl DockerKind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Container => "container",
            Self::Image => "image",
            Self::Network => "network",
            Self::Volume => "volume",
            Self::BuildCache => "build_cache",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    Path {
        path: PathBuf,
        root: PathBuf,
        identity: FileIdentity,
        method: Method,
    },
    Docker {
        engine: String,
        engine_identity: Option<String>,
        kind: DockerKind,
        id: String,
        refs: BTreeSet<String>,
        digests: BTreeSet<String>,
        created: Option<String>,
        cache_limit: Option<CacheLimit>,
        consent: Option<ContainerConsent>,
        used_elsewhere: InUse,
    },
}

impl Target {
    pub fn find_path(&self) -> Option<&Path> {
        match self {
            Self::Path { path, .. } => Some(path),
            Self::Docker { .. } => None,
        }
    }
}
