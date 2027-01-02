use std::path::{Path, PathBuf};

use crate::exec::owner::FixedCommand;
use crate::exec::write_with_variables;
use crate::model::FileIdentity;

#[derive(Debug, PartialEq, Eq)]
pub enum OwnProgram {
    Package {
        file: PathBuf,
        manager: &'static str,
        command: String,
        needs_password: bool,
        removal: PackageRemoval,
    },
    File {
        file: PathBuf,
        identity: FileIdentity,
    },
    ByHand {
        file: Option<PathBuf>,
        advice: Advice,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Advice {
    pub what_to_do: String,
    pub why: String,
}

impl Advice {
    pub(super) fn new(what_to_do: impl Into<String>, why: impl Into<String>) -> Self {
        Self {
            what_to_do: what_to_do.into(),
            why: why.into(),
        }
    }

    pub(super) fn run(command: &str, why: impl Into<String>) -> Self {
        Self::new(format!("run: {command}"), why)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct PackageRemoval {
    pub(super) command: &'static FixedCommand,
    pub(super) given: PathBuf,
}

impl OwnProgram {
    pub fn file(&self) -> Option<&Path> {
        match self {
            Self::Package { file, .. } | Self::File { file, .. } => Some(file),
            Self::ByHand { file, .. } => file.as_deref(),
        }
    }

    pub fn say_what_to_do(&self) -> String {
        match self {
            Self::Package { command, .. } => format!("run: {command}"),
            Self::File { file, .. } => format!("run: {}", write_removal_of(file)),
            Self::ByHand { advice, .. } => advice.what_to_do.clone(),
        }
    }
}

pub(super) fn write_removal_of(file: &Path) -> String {
    let file = file.to_string_lossy().into_owned();
    write_with_variables(&["sudo".into(), "rm".into(), file], &[])
}
