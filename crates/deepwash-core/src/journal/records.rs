use std::path::PathBuf;
use std::time::SystemTime;

use super::Outcome;
use super::line::PATH_KIND;
use crate::model::Size;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct History {
    pub runs: Vec<RunRecord>,
    pub unreadable_lines: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunRecord {
    pub run: String,
    pub started: SystemTime,
    pub items: Vec<ItemRecord>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemRecord {
    pub id: String,
    pub tool: String,
    pub group: String,
    pub label: String,
    pub kind: String,
    pub target: String,
    pub path: Option<PathBuf>,
    pub rule: Option<String>,
    pub time: SystemTime,
    pub outcome: Option<Outcome>,
    pub freed: Size,
}

impl ItemRecord {
    pub fn is_folder(&self) -> bool {
        self.kind == PATH_KIND
    }

    pub fn is_interrupted(&self) -> bool {
        self.outcome.is_none()
    }
}
