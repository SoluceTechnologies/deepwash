use std::fs;
use std::path::Path;
use std::sync::Arc;

use toml_edit::DocumentMut;

use super::candidate::Candidate;
use super::file_names::{holds_any, holds_file};
use super::project_files::{NODE_LOCKS, PYTHON_LOCKS};
use crate::platform::{DirEntryMeta, metadata};

const NODE_PROJECT: &str = "package.json";
const PNPM_WORKSPACE: &str = "pnpm-workspace.yaml";
const PYTHON_PROJECT: &str = "pyproject.toml";
const UV_LOCK: &str = "uv.lock";

#[derive(Debug, Clone, Copy)]
pub enum Ecosystem {
    Node,
    Python,
}

#[derive(Debug, Clone, Default)]
pub struct Workspaces {
    node: Option<Arc<Path>>,
    python: Option<Arc<Path>>,
}

impl Workspaces {
    pub fn enter(&mut self, folder: &Path, listing: &[DirEntryMeta]) {
        if holds_any(listing, NODE_LOCKS) {
            let is_workspace = declares_node_workspace(folder, listing);
            self.node = is_workspace.then(|| folder.into());
        }
        if holds_any(listing, PYTHON_LOCKS) {
            let is_workspace = declares_uv_workspace(folder, listing);
            self.python = is_workspace.then(|| folder.into());
        }
    }

    pub fn find_around(
        &self,
        candidate: &Candidate,
        listing_beside: &[DirEntryMeta],
    ) -> Option<Arc<Path>> {
        match candidate.rule.workspace? {
            Ecosystem::Node if holds_install_record(candidate) => None,
            Ecosystem::Node => self.node.clone(),
            Ecosystem::Python if holds_file(listing_beside, PYTHON_PROJECT) => self.python.clone(),
            Ecosystem::Python => None,
        }
    }
}

fn holds_install_record(candidate: &Candidate) -> bool {
    let mut records = candidate.rule.install_records.iter();
    records.any(|record| metadata(&candidate.path.join(record)).is_ok())
}

fn declares_node_workspace(folder: &Path, listing: &[DirEntryMeta]) -> bool {
    holds_file(listing, PNPM_WORKSPACE)
        || fs::read(folder.join(NODE_PROJECT))
            .ok()
            .and_then(|text| serde_json::from_slice::<serde_json::Value>(&text).ok())
            .is_some_and(|project| !project["workspaces"].is_null())
}

fn declares_uv_workspace(folder: &Path, listing: &[DirEntryMeta]) -> bool {
    holds_file(listing, UV_LOCK)
        && fs::read_to_string(folder.join(PYTHON_PROJECT))
            .ok()
            .and_then(|text| text.parse::<DocumentMut>().ok())
            .is_some_and(|project| {
                let uv = project.get("tool").and_then(|tool| tool.get("uv"));
                uv.and_then(|uv| uv.get("workspace")).is_some()
            })
}
