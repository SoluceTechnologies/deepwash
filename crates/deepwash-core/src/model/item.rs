use std::cmp::Reverse;
use std::path::Path;
use std::time::SystemTime;

use super::{Size, Target, WhyNotAvailable, WhyNotTicked};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tool {
    Clean,
    Docker,
    Purge,
    Installer,
    Analyze,
    Uninstall,
    Optimize,
}

impl Tool {
    pub const ALL: [Self; 7] = [
        Self::Clean,
        Self::Docker,
        Self::Purge,
        Self::Installer,
        Self::Analyze,
        Self::Uninstall,
        Self::Optimize,
    ];
    pub const IN_THE_OVERVIEW: &'static [Self] =
        &[Self::Clean, Self::Docker, Self::Purge, Self::Installer];

    pub fn name(self) -> &'static str {
        match self {
            Self::Clean => "clean",
            Self::Docker => "docker",
            Self::Purge => "purge",
            Self::Installer => "installer",
            Self::Analyze => "analyze",
            Self::Uninstall => "uninstall",
            Self::Optimize => "optimize",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Risk {
    Safe,
    Costly,
    Data,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum State {
    Available,
    Protected(WhyNotAvailable),
    Skipped(WhyNotAvailable),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub id: String,
    pub tool: Tool,
    pub group: String,
    pub label: String,
    pub details: Vec<(String, String)>,
    pub reasons_not_ticked: Vec<WhyNotTicked>,
    pub target: Target,
    pub size: Size,
    pub risk: Risk,
    pub preselected: bool,
    pub state: State,
    pub last_used: Option<SystemTime>,
    pub blocked_by: Vec<String>,
    pub stops_first: Vec<Self>,
}

impl Item {
    pub fn find_path(&self) -> Option<&Path> {
        self.target.find_path()
    }

    pub fn list_reasons_not_ticked(&self) -> impl Iterator<Item = &str> {
        let mut reasons: Vec<&WhyNotTicked> = self.reasons_not_ticked.iter().collect();
        reasons.sort_by_key(|reason| Reverse(reason.weight));
        reasons.into_iter().map(|reason| reason.text.as_str())
    }
}
