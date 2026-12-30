use std::path::Path;

use super::candidate::Candidate;
use super::doubt::Doubt;
use super::objection::Objection;
use crate::model::{Item, Method, NOT_TICKED, Risk, Size, State, Target, Tool};
use crate::sanitize::escape_text;

const KIND: &str = "Kind";

pub fn describe(
    candidate: &Candidate,
    objection: Option<&Objection>,
    known_doubts: &[Doubt],
) -> Item {
    let mut details = vec![(KIND.to_string(), candidate.rule.kind.to_string())];
    details.extend(describe_doubts(known_doubts));
    Item {
        id: identify(&candidate.path),
        tool: Tool::Purge,
        group: escape_text(candidate.project.as_os_str()),
        label: write_label(candidate),
        details,
        target: Target::Path {
            path: candidate.path.clone(),
            root: candidate.root.to_path_buf(),
            identity: candidate.meta.identity,
            method: Method::Delete,
        },
        size: Size::Unknown,
        risk: judge_risk(candidate, known_doubts),
        preselected: false,
        state: objection.map_or(State::Available, |objection| {
            State::Skipped(objection.to_string())
        }),
        last_used: None,
        blocked_by: Vec::new(),
    }
}

fn judge_risk(candidate: &Candidate, known_doubts: &[Doubt]) -> Risk {
    if known_doubts.iter().any(Doubt::is_about_unsaved_work) {
        Risk::Data
    } else {
        candidate.risk()
    }
}

pub fn describe_doubts(doubts: &[Doubt]) -> Vec<(String, String)> {
    doubts
        .iter()
        .map(|doubt| (NOT_TICKED.to_string(), doubt.to_string()))
        .collect()
}

pub fn identify(path: &Path) -> String {
    escape_text(path.as_os_str())
}

fn write_label(candidate: &Candidate) -> String {
    let path = &candidate.path;
    let inside_project = path.strip_prefix(&candidate.project).unwrap_or(path);
    escape_text(inside_project.as_os_str())
}
