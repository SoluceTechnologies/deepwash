use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    Delete,
    EmptyContents,
    Trash,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FileIdentity {
    pub volume: u64,
    pub file: u128,
    pub created: Option<SystemTime>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DockerKind {
    Container,
    Image,
    Network,
    Volume,
    BuildCache,
    BuildRecords,
}

impl DockerKind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Container => "container",
            Self::Image => "image",
            Self::Network => "network",
            Self::Volume => "volume",
            Self::BuildCache => "build_cache",
            Self::BuildRecords => "build_records",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CacheLimit {
    UnusedSince(SystemTime),
    EveryUnusedRecord,
}

impl CacheLimit {
    pub fn count_age(self, now: SystemTime) -> Option<Duration> {
        match self {
            Self::EveryUnusedRecord => Some(Duration::ZERO),
            Self::UnusedSince(moment) => {
                let age = now.duration_since(moment).ok();
                age.filter(|age| !age.is_zero())
            }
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
        kind: DockerKind,
        id: String,
        refs: BTreeSet<String>,
        created: Option<String>,
        cache_limit: Option<CacheLimit>,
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

#[cfg(test)]
mod tests;
