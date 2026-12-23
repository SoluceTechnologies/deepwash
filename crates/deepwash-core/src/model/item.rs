use std::time::SystemTime;

use super::{Size, Target};

#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tool {
    Docker,
    Purge,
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
