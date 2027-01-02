use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use super::Outcome;
use crate::model::{Item, Size, Target};
use crate::platform::{RawPath, encode_raw_path};
use crate::providers::read_rule_id;

pub(super) const LINE_VERSION: u32 = 1;
pub(super) const PATH_KIND: &str = "path";
const COMMAND_KIND: &str = "command";
const REPORT_KIND: &str = "report";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Phase {
    Begin,
    End,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum OutcomeName {
    Removed,
    Trashed,
    Skipped,
    Failed,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum CertaintyName {
    AtLeast,
    Estimated,
    Unknown,
}

#[derive(Debug, Serialize, Deserialize)]
pub(super) struct Line {
    pub version: u32,
    pub time: u64,
    pub run: String,
    pub phase: Phase,
    pub tool: String,
    pub item: String,
    pub group: String,
    pub label: String,
    pub kind: String,
    pub target: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_raw: Option<RawPath>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub engine: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub references: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub command: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub variables_from_environment: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outcome: Option<OutcomeName>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bytes: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub certainty: Option<CertaintyName>,
}

impl Line {
    pub(super) fn describe(run: &str, phase: Phase, item: &Item) -> Self {
        let mut line = Self {
            version: LINE_VERSION,
            time: read_clock_in_milliseconds(),
            run: run.to_string(),
            phase,
            tool: item.tool.name().to_string(),
            item: item.id.clone(),
            group: item.group.clone(),
            label: item.label.clone(),
            kind: String::new(),
            target: String::new(),
            target_raw: None,
            engine: None,
            references: Vec::new(),
            rule: read_rule_id(item).map(str::to_string),
            command: Vec::new(),
            variables_from_environment: Vec::new(),
            outcome: None,
            reason: None,
            bytes: None,
            certainty: None,
        };
        line.describe_target(&item.target);
        line
    }

    pub(super) fn record_outcome(&mut self, outcome: &Outcome, size: Size) {
        let (name, reason) = match outcome {
            Outcome::Removed => (OutcomeName::Removed, None),
            Outcome::Trashed => (OutcomeName::Trashed, None),
            Outcome::Skipped(reason) => (OutcomeName::Skipped, Some(reason.clone())),
            Outcome::Failed(reason) => (OutcomeName::Failed, Some(reason.clone())),
        };
        self.outcome = Some(name);
        self.reason = reason;
        (self.bytes, self.certainty) = match outcome.count_as_freed(size) {
            Size::Exact(bytes) => (Some(bytes), None),
            Size::AtLeast(bytes) => (Some(bytes), Some(CertaintyName::AtLeast)),
            Size::Estimated(bytes) => (Some(bytes), Some(CertaintyName::Estimated)),
            Size::Unknown => (None, Some(CertaintyName::Unknown)),
        };
    }

    pub(super) fn read_freed(&self) -> Size {
        if self.outcome.is_none() {
            return Size::Unknown;
        }
        let bytes = self.bytes.unwrap_or(0);
        match self.certainty {
            None => Size::Exact(bytes),
            Some(CertaintyName::AtLeast) => Size::AtLeast(bytes),
            Some(CertaintyName::Estimated) => Size::Estimated(bytes),
            Some(CertaintyName::Unknown) => Size::Unknown,
        }
    }

    pub(super) fn read_outcome(&self) -> Option<Outcome> {
        let reason = || self.reason.clone().unwrap_or_default();
        self.outcome.map(|name| match name {
            OutcomeName::Removed => Outcome::Removed,
            OutcomeName::Trashed => Outcome::Trashed,
            OutcomeName::Skipped => Outcome::Skipped(reason()),
            OutcomeName::Failed => Outcome::Failed(reason()),
        })
    }

    fn describe_target(&mut self, target: &Target) {
        let (kind, text) = match target {
            Target::Path { path, .. } => {
                if path.to_str().is_none() {
                    self.target_raw = Some(encode_raw_path(path));
                }
                (PATH_KIND, path.to_string_lossy().into_owned())
            }
            Target::Docker {
                engine,
                kind,
                id,
                refs,
                ..
            } => {
                self.engine = Some(engine.clone());
                self.references = refs.iter().cloned().collect();
                (kind.name(), id.clone())
            }
            Target::Owner {
                command,
                command_line,
                passed_on,
                ..
            } => {
                self.command.clone_from(command_line);
                let names = passed_on.iter().map(|variable| variable.name().to_string());
                self.variables_from_environment = names.collect();
                (COMMAND_KIND, command.name().to_string())
            }
            Target::Report { .. } => (REPORT_KIND, String::new()),
        };
        self.kind = kind.to_string();
        self.target = text;
    }
}

fn read_clock_in_milliseconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| {
            u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX)
        })
}
