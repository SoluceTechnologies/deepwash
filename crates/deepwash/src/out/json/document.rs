use std::env::consts::OS;
use std::fmt::Write;

use deepwash_core::sanitize::clean_text;
use serde::Serialize;

use super::ConfigEntry;
use super::analyze::AnalysisEntry;
use super::engine::EngineEntry;
use super::entries::{FreedEntry, ItemEntry, SizeEntry, SkippedEntry};
use super::history::RunEntry;
use super::overview::OverviewEntry;
use super::remove::OwnRemovalEntry;
use super::rules::RuleEntry;
use super::status::StatusEntry;
use super::touch_id::TouchIdEntry;
use super::update::UpdateEntry;
use crate::exit::{Exit, Failure};

const SCHEMA_VERSION: u32 = 1;
const WITHOUT_A_DRY_RUN: [&str; 5] = ["config", "history", "rules", "touchid", "update"];

#[derive(Debug, Serialize)]
pub struct Document {
    pub schema_version: u32,
    pub command: Option<String>,
    pub platform: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dry_run: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub incomplete: Option<bool>,
    pub cancelled: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub engines: Option<Vec<EngineEntry>>,
    pub items: Vec<ItemEntry>,
    pub skipped: Vec<SkippedEntry>,
    pub totals: Totals,
    pub notes: Vec<String>,
    pub errors: Vec<ErrorEntry>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub runs: Option<Vec<RunEntry>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub config: Option<ConfigEntry>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub overview: Option<OverviewEntry>,
    #[serde(flatten, skip_serializing_if = "Option::is_none")]
    pub analysis: Option<AnalysisEntry>,
    #[serde(flatten, skip_serializing_if = "Option::is_none")]
    pub status: Option<StatusEntry>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rules: Option<Vec<RuleEntry>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub touch_id: Option<TouchIdEntry>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub own_removal: Option<OwnRemovalEntry>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub update: Option<UpdateEntry>,
}

#[derive(Debug, Default, Serialize)]
pub struct Totals {
    pub items: usize,
    pub skipped: usize,
    pub hidden: usize,
    pub ticked: usize,
    pub ticked_size: SizeEntry,
    pub removal: Option<RemovalTotals>,
}

#[derive(Debug, Serialize)]
pub struct RemovalTotals {
    pub removed: u32,
    pub skipped: u32,
    pub failed: u32,
    pub trashed: u32,
    #[serde(flatten)]
    pub freed: FreedEntry,
    pub free_space_gain: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub in_trash_at: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub restart_needed_by: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub still_there: Vec<StillThereEntry>,
}

#[derive(Debug, Serialize)]
pub struct StillThereEntry {
    pub path: String,
    pub was_shown: bool,
    pub reason: Option<String>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct ErrorEntry {
    pub id: Option<String>,
    pub message: String,
}

impl From<&Failure> for ErrorEntry {
    fn from(failure: &Failure) -> Self {
        let lines = failure.message.lines();
        let lines: Vec<String> = lines.map(|line| clean_text(line.as_ref())).collect();
        Self {
            id: None,
            message: lines.join("\n"),
        }
    }
}

impl Document {
    pub fn new(command: Option<&str>) -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            command: command.map(str::to_string),
            platform: OS,
            dry_run: None,
            incomplete: None,
            cancelled: false,
            engines: None,
            items: Vec::new(),
            skipped: Vec::new(),
            totals: Totals::default(),
            notes: Vec::new(),
            errors: Vec::new(),
            runs: None,
            config: None,
            overview: None,
            analysis: None,
            status: None,
            rules: None,
            touch_id: None,
            own_removal: None,
            update: None,
        }
    }

    pub fn of_failure(command: Option<&str>, dry_run: bool, failure: &Failure) -> Self {
        Self {
            cancelled: failure.exit == Exit::Cancelled,
            errors: vec![failure.into()],
            dry_run: command
                .is_none_or(|name| !WITHOUT_A_DRY_RUN.contains(&name))
                .then_some(dry_run),
            ..Self::new(command)
        }
    }

    pub fn render(&self) -> serde_json::Result<String> {
        serde_json::to_string_pretty(self).map(|text| finish(&text))
    }

    pub fn render_on_one_line(&self) -> serde_json::Result<String> {
        serde_json::to_string(self).map(|text| finish(&text))
    }
}

fn finish(text: &str) -> String {
    format!("{}\n", escape_hidden_characters(text))
}

pub fn escape_hidden_characters(json: &str) -> String {
    let mut escaped = String::with_capacity(json.len());
    for character in json.chars() {
        let is_shown = character.is_ascii_graphic()
            || matches!(character, ' ' | '\n')
            || clean_text(character.encode_utf8(&mut [0; 4]).as_ref())
                != char::REPLACEMENT_CHARACTER.to_string();
        if is_shown || character == char::REPLACEMENT_CHARACTER {
            escaped.push(character);
        } else {
            let _ = write!(escaped, "\\u{:04x}", u32::from(character));
        }
    }
    escaped
}
