use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use deepwash_core::journal::Outcome;
use deepwash_core::model::{Item, Method, Risk, Size, Target, Tool};
use deepwash_core::providers::read_rule_id;
use deepwash_core::providers::uninstall::is_left_by_what_is_gone;
use serde::Serialize;

use super::engine::ObjectEntry;
use super::upkeep::UpkeepEntry;
use crate::out::text::{VERSION, find_compose_project, find_fact};
use crate::out::way_out::WayOut;
use crate::run::{EngineSummary, ItemResult, find_rule, is_left_behind};

#[derive(Debug, Serialize)]
pub struct ItemEntry {
    #[serde(flatten)]
    pub identity: Identity,
    pub size: SizeEntry,
    pub last_changed: Option<i64>,
    pub last_used: Option<i64>,
    pub risk: &'static str,
    pub ticked: bool,
    pub reasons_not_ticked: Vec<String>,
    pub result: Option<ResultEntry>,
}

#[derive(Debug, Serialize)]
pub struct SkippedEntry {
    #[serde(flatten)]
    pub identity: Identity,
    pub size: SizeEntry,
    pub reason: String,
}

#[derive(Debug, Serialize)]
pub struct Identity {
    pub id: String,
    pub path: Option<String>,
    pub tool: &'static str,
    #[serde(flatten)]
    pub object: Option<ObjectEntry>,
    #[serde(flatten)]
    pub upkeep: Option<UpkeepEntry>,
    pub project: Option<String>,
    pub rule: Option<String>,
    pub family: Option<&'static str>,
    pub method: Option<&'static str>,
    pub command: Option<Vec<String>>,
    pub variables_from_environment: Option<Vec<String>>,
    pub name: String,
    #[serde(flatten)]
    pub application: Option<ApplicationEntry>,
    pub details: Vec<DetailEntry>,
}

#[derive(Debug, Serialize)]
pub struct ApplicationEntry {
    pub source: Option<String>,
    pub version: Option<String>,
    pub leftover_of: Option<Vec<String>>,
}

#[derive(Debug, Serialize)]
pub struct DetailEntry {
    pub name: String,
    pub value: String,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct SizeEntry {
    pub bytes: Option<u64>,
    pub certainty: Certainty,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Certainty {
    Exact,
    AtLeast,
    Estimated,
    Unknown,
}

#[derive(Debug, Serialize)]
pub struct ResultEntry {
    pub outcome: &'static str,
    pub reason: Option<String>,
    #[serde(flatten)]
    pub freed: FreedEntry,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct FreedEntry {
    pub bytes: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub certainty: Option<Certainty>,
}

impl Identity {
    pub fn describe(item: &Item, engines: &[EngineSummary]) -> Self {
        Self {
            id: item.id.clone(),
            path: item.find_path().and_then(Path::to_str).map(str::to_string),
            tool: item.tool.name(),
            object: ObjectEntry::describe(item, engines),
            upkeep: UpkeepEntry::describe(item),
            project: find_project(item),
            rule: read_rule_id(item).map(str::to_string),
            family: find_rule(item).map(|rule| rule.family.name()),
            method: match &item.target {
                Target::Path { method, .. } => Some(name_method(*method)),
                Target::Docker { .. } | Target::Owner { .. } | Target::Report { .. } => None,
            },
            command: find_words(&item.target).map(<[String]>::to_vec),
            variables_from_environment: list_variables_from_environment(&item.target),
            name: match item.tool {
                Tool::Clean => item.group.clone(),
                Tool::Docker
                | Tool::Purge
                | Tool::Installer
                | Tool::Analyze
                | Tool::Uninstall
                | Tool::Optimize => item.label.clone(),
            },
            application: ApplicationEntry::describe(item),
            details: item
                .details
                .iter()
                .map(|(name, value)| DetailEntry {
                    name: name.clone(),
                    value: value.clone(),
                })
                .collect(),
        }
    }
}

impl ApplicationEntry {
    fn describe(item: &Item) -> Option<Self> {
        let is_known = item.tool == Tool::Uninstall;
        is_known.then(|| Self {
            source: (!is_left_by_what_is_gone(item)).then(|| item.group.clone()),
            version: find_fact(item, VERSION).map(str::to_string),
            leftover_of: is_left_behind(item).then(|| item.blocked_by.clone()),
        })
    }
}

fn find_project(item: &Item) -> Option<String> {
    match item.tool {
        Tool::Purge => Some(item.group.clone()),
        Tool::Docker => find_compose_project(item).map(str::to_string),
        Tool::Clean | Tool::Installer | Tool::Analyze | Tool::Uninstall | Tool::Optimize => None,
    }
}

fn list_variables_from_environment(target: &Target) -> Option<Vec<String>> {
    let variables = target.list_variables_passed_on().iter();
    let names = variables.map(|variable| variable.name().to_string());
    find_words(target).map(|_| names.collect())
}

fn find_words(target: &Target) -> Option<&[String]> {
    target.find_command_line().filter(|words| !words.is_empty())
}

fn name_method(method: Method) -> &'static str {
    match method {
        Method::Delete => "delete",
        Method::EmptyContents => "empty",
        Method::Trash => "trash",
    }
}

impl Default for SizeEntry {
    fn default() -> Self {
        Size::Exact(0).into()
    }
}

impl From<Size> for SizeEntry {
    fn from(size: Size) -> Self {
        let certainty = match size {
            Size::Exact(_) => Certainty::Exact,
            Size::AtLeast(_) => Certainty::AtLeast,
            Size::Estimated(_) => Certainty::Estimated,
            Size::Unknown => Certainty::Unknown,
        };
        Self {
            bytes: (size != Size::Unknown).then(|| size.known_bytes()),
            certainty,
        }
    }
}

impl From<Size> for FreedEntry {
    fn from(size: Size) -> Self {
        let SizeEntry { bytes, certainty } = size.into();
        Self {
            bytes,
            certainty: (certainty != Certainty::Exact).then_some(certainty),
        }
    }
}

impl ResultEntry {
    pub fn describe(result: &ItemResult, way_out: WayOut) -> Self {
        let (outcome, reason) = name_outcome(Some(&result.outcome), way_out);
        Self {
            outcome,
            reason,
            freed: result.freed.into(),
        }
    }
}

pub fn name_outcome(outcome: Option<&Outcome>, way_out: WayOut) -> (&'static str, Option<String>) {
    match outcome {
        None => ("not_finished", None),
        Some(Outcome::Removed) => (way_out.say_done(), None),
        Some(Outcome::Trashed) => ("trashed", None),
        Some(Outcome::Skipped(reason)) => ("skipped", Some(reason.clone())),
        Some(Outcome::Failed(reason)) => ("failed", Some(reason.clone())),
    }
}

pub fn name_risk(risk: Risk) -> &'static str {
    match risk {
        Risk::Safe => "safe",
        Risk::Costly => "costly",
        Risk::Data => "data",
    }
}

pub fn count_seconds(time: SystemTime) -> i64 {
    let count = |elapsed: Duration| i64::try_from(elapsed.as_secs()).unwrap_or(i64::MAX);
    match time.duration_since(UNIX_EPOCH) {
        Ok(since) => count(since),
        Err(before) => -count(before.duration()),
    }
}
