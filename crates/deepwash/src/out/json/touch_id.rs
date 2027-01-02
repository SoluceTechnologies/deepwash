use deepwash_core::exec::TouchId;
use serde::Serialize;

use super::Document;
use crate::cli::Global;
use crate::commands::TouchIdReport;

#[derive(Debug, Serialize)]
pub struct TouchIdEntry {
    pub state: &'static str,
    pub change: Option<PolicyEntry>,
    pub changed: bool,
}

#[derive(Debug, Serialize)]
pub struct PolicyEntry {
    pub file: String,
    pub contents: String,
    pub commands: Vec<String>,
}

pub fn describe_touch_id_as_document(report: &TouchIdReport, global: &Global) -> Document {
    let change = report.change.as_ref().map(|change| PolicyEntry {
        file: change.file.to_string_lossy().into_owned(),
        contents: change.contents.clone(),
        commands: change.commands.clone(),
    });
    let entry = TouchIdEntry {
        state: name_state(report.state),
        change,
        changed: report.is_changed,
    };
    Document {
        dry_run: Some(!global.may_remove()),
        touch_id: Some(entry),
        ..Document::new(Some("touchid"))
    }
}

fn name_state(state: TouchId) -> &'static str {
    match state {
        TouchId::Off => "off",
        TouchId::On => "on",
        TouchId::OnByHand => "on_by_hand",
        TouchId::OnInSudoItself => "on_in_sudo",
    }
}
