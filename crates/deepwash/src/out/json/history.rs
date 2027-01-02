use deepwash_core::journal::{History, ItemRecord};
use deepwash_core::model::Tool;
use serde::Serialize;

use super::entries::{FreedEntry, count_seconds, name_outcome};
use crate::out::wording::Wording;

#[derive(Debug, Serialize)]
pub struct RunEntry {
    pub run: String,
    pub started: i64,
    pub items: Vec<RecordEntry>,
}

#[derive(Debug, Serialize)]
pub struct RecordEntry {
    pub id: String,
    pub path: Option<String>,
    pub tool: String,
    pub kind: Option<String>,
    pub project: Option<String>,
    pub rule: Option<String>,
    pub command: Option<Vec<String>>,
    pub variables_from_environment: Option<Vec<String>>,
    pub name: String,
    pub time: i64,
    pub outcome: &'static str,
    pub reason: Option<String>,
    #[serde(flatten)]
    pub freed: FreedEntry,
}

pub fn list_runs(history: &History) -> Vec<RunEntry> {
    let runs = history.runs.iter();
    runs.map(|run| RunEntry {
        run: run.run.clone(),
        started: count_seconds(run.started),
        items: run.items.iter().map(describe_record).collect(),
    })
    .collect()
}

fn describe_record(item: &ItemRecord) -> RecordEntry {
    let (outcome, reason) = name_outcome(item.outcome.as_ref(), Wording::of_recorded(&item.tool));
    let path = item.path.as_ref().and_then(|path| path.to_str());
    let is_object = item.tool == Tool::Docker.name();
    RecordEntry {
        id: item.id.clone(),
        path: path.map(str::to_string),
        tool: item.tool.clone(),
        kind: is_object.then(|| item.kind.clone()),
        project: (item.tool == Tool::Purge.name()).then(|| item.group.clone()),
        rule: item.rule.clone(),
        command: (!item.command.is_empty()).then(|| item.command.clone()),
        variables_from_environment: (!item.command.is_empty())
            .then(|| item.variables_from_environment.clone()),
        name: if item.tool == Tool::Clean.name() {
            item.group.clone()
        } else {
            item.label.clone()
        },
        time: count_seconds(item.time),
        outcome,
        reason,
        freed: item.freed.into(),
    }
}
