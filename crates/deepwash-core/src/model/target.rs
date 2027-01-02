use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use super::{CacheLimit, ContainerConsent, InUse, Method, OwnerCommand, PassedOn};

pub const SUDO: &str = "sudo";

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
    Owner {
        command: OwnerCommand,
        command_line: Vec<String>,
        passed_on: Vec<PassedOn>,
        extra: Vec<String>,
        place: Option<PathBuf>,
        also_changes: Vec<PathBuf>,
        shown: Option<String>,
    },
    Report {
        shows_more: String,
    },
}

impl Target {
    pub fn find_path(&self) -> Option<&Path> {
        match self {
            Self::Path { path, .. } => Some(path),
            Self::Owner { place, .. } => place.as_deref(),
            Self::Docker { .. } | Self::Report { .. } => None,
        }
    }

    pub(crate) fn explain_why_it_may_not_take(
        &self,
        held: &Self,
        is_same_place: bool,
    ) -> Option<&'static str> {
        match (self, held) {
            (Self::Path { method, .. }, Self::Path { method: other, .. }) => {
                method.explain_why_it_may_not_take(*other, is_same_place)
            }
            (Self::Path { .. }, Self::Owner { .. }) => Some("which only its own program may clean"),
            (Self::Owner { .. }, Self::Path { .. } | Self::Owner { .. }) => {
                is_same_place.then_some("which is cleaned in another way")
            }
            (Self::Docker { .. } | Self::Report { .. }, _)
            | (_, Self::Docker { .. } | Self::Report { .. }) => None,
        }
    }

    pub fn list_folders_changed_too(&self) -> impl Iterator<Item = &Path> {
        let also = match self {
            Self::Owner { also_changes, .. } => also_changes.as_slice(),
            Self::Path { .. } | Self::Docker { .. } | Self::Report { .. } => &[],
        };
        also.iter().map(PathBuf::as_path)
    }

    pub fn list_changed_folders(&self) -> impl Iterator<Item = &Path> {
        let place = self.find_path().into_iter();
        place.chain(self.list_folders_changed_too())
    }

    pub fn find_command_line(&self) -> Option<&[String]> {
        match self {
            Self::Owner { command_line, .. } => Some(command_line),
            Self::Path { .. } | Self::Docker { .. } | Self::Report { .. } => None,
        }
    }

    pub fn list_variables_passed_on(&self) -> &[PassedOn] {
        match self {
            Self::Owner { passed_on, .. } => passed_on,
            Self::Path { .. } | Self::Docker { .. } | Self::Report { .. } => &[],
        }
    }

    pub fn needs_a_password(&self) -> bool {
        let words = self.find_command_line().unwrap_or_default();
        words.first().is_some_and(|word| word == SUDO)
    }
}
