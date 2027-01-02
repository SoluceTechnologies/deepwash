use super::answer::Answer;
use super::computer::Computer;
use crate::safety::System;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UpkeepTask {
    pub id: &'static str,
    pub name: &'static str,
    pub system: System,
    pub changes: &'static str,
    pub why: &'static str,
    pub source: &'static str,
    pub needs_administrator: bool,
    pub action: UpkeepAction,
    pub later: Option<&'static str>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpkeepAction {
    Report { shows_more: &'static str },
}

pub(super) type Check = fn(&Computer) -> Answer;

pub(super) struct Row {
    pub task: UpkeepTask,
    pub check: Check,
}
