use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::model::{Item, Method, Plan, Risk, Size, State, Target, Tool, Weight, WhyNotTicked};
use crate::platform::{Kind, Meta};
use crate::sanitize::escape_text;

const CHOSEN_BY_HAND: &str = "you chose it yourself";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Marked {
    pub path: PathBuf,
    pub shown: Meta,
    pub size: Size,
    pub newest: Option<SystemTime>,
}

pub fn plan_removal(root: &Path, marked: &[Marked]) -> Plan {
    Plan {
        items: marked.iter().map(|mark| describe(root, mark)).collect(),
        ..Plan::default()
    }
}

fn describe(root: &Path, mark: &Marked) -> Item {
    let path = &mark.path;
    let inside_the_root = path.strip_prefix(root).unwrap_or(path);
    Item {
        id: escape_text(path.as_os_str()),
        tool: Tool::Analyze,
        group: escape_text(root.as_os_str()),
        label: escape_text(inside_the_root.as_os_str()),
        details: vec![("Kind".into(), name_kind(mark.shown.kind).into())],
        reasons_not_ticked: vec![WhyNotTicked::new(CHOSEN_BY_HAND, Weight::Decided)],
        target: Target::Path {
            path: path.clone(),
            root: root.to_path_buf(),
            identity: mark.shown.identity,
            method: Method::Trash,
        },
        size: mark.size,
        risk: Risk::Data,
        preselected: false,
        state: find_objection(root, path).map_or(State::Available, |objection| {
            State::Skipped(objection.into())
        }),
        last_used: mark.newest,
        blocked_by: Vec::new(),
    }
}

fn find_objection(root: &Path, path: &Path) -> Option<&'static str> {
    if path == root {
        Some("it is the folder that you analyse. Choose what is inside it")
    } else if !path.starts_with(root) {
        Some("it is outside the folder that you analyse. Analyse a folder that holds it")
    } else {
        None
    }
}

fn name_kind(kind: Kind) -> &'static str {
    match kind {
        Kind::Dir => "folder",
        Kind::File => "file",
        Kind::Symlink => "link",
        Kind::Other => "special file",
    }
}
