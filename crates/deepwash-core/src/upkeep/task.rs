use super::answer::Answer;
use super::computer::Computer;
use crate::model::OwnerCommand;
use crate::safety::System;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UpkeepTask {
    pub id: &'static str,
    pub name: &'static str,
    pub system: System,
    pub why: &'static str,
    pub source: &'static str,
    pub action: UpkeepAction,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpkeepAction {
    Command {
        command: OwnerCommand,
        changes: &'static str,
    },
    Report {
        shows_more: &'static str,
    },
}

pub(super) type Check = fn(&Computer) -> Answer;

pub(super) struct Row {
    pub task: UpkeepTask,
    pub check: Check,
}
