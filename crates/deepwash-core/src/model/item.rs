use std::path::Path;
use std::time::SystemTime;

use super::{Size, Target};

pub const NOT_TICKED: &str = "Not ticked";

#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tool {
    Docker,
    Purge,
}

impl Tool {
    pub const ALL: [Self; 2] = [Self::Docker, Self::Purge];

    pub fn name(self) -> &'static str {
        match self {
            Self::Docker => "docker",
            Self::Purge => "purge",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Risk {
    Safe,
    Costly,
    Data,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum State {
    Available,
    Protected(String),
    Skipped(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub id: String,
    pub tool: Tool,
    pub group: String,
    pub label: String,
    pub details: Vec<(String, String)>,
    pub target: Target,
    pub size: Size,
    pub risk: Risk,
    pub preselected: bool,
    pub state: State,
    pub last_used: Option<SystemTime>,
    pub blocked_by: Vec<String>,
}

impl Item {
    pub fn find_path(&self) -> Option<&Path> {
        self.target.find_path()
    }

    pub fn list_reasons_not_ticked(&self) -> impl Iterator<Item = &str> {
        let reasons = self.details.iter().filter(|(name, _)| name == NOT_TICKED);
        reasons.map(|(_, reason)| reason.as_str())
    }
}
