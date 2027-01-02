use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use super::{CacheLimit, ContainerConsent, InUse, Method, OwnerCommand};

pub const SUDO: &str = "sudo";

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
    Owner {
        command: OwnerCommand,
        command_line: Vec<String>,
        extra: Vec<String>,
        place: PathBuf,
        also_changes: Vec<PathBuf>,
        shown: Option<String>,
    },
}

impl Target {
    pub fn find_path(&self) -> Option<&Path> {
        match self {
            Self::Path { path, .. } | Self::Owner { place: path, .. } => Some(path),
            Self::Docker { .. } => None,
        }
    }

    pub fn list_changed_folders(&self) -> impl Iterator<Item = &Path> {
        let also = match self {
            Self::Owner { also_changes, .. } => also_changes.as_slice(),
            Self::Path { .. } | Self::Docker { .. } => &[],
        };
        self.find_path()
            .into_iter()
            .chain(also.iter().map(PathBuf::as_path))
    }

    pub fn find_command_line(&self) -> Option<&[String]> {
        match self {
            Self::Owner { command_line, .. } => Some(command_line),
            Self::Path { .. } | Self::Docker { .. } => None,
        }
    }

    pub fn needs_a_password(&self) -> bool {
        let words = self.find_command_line().unwrap_or_default();
        words.first().is_some_and(|word| word == SUDO)
    }
}
