use std::collections::HashSet;
use std::path::Path;

use deepwash_core::model::{Item, Method, Target, Tool};

use super::Findings;
use crate::out::way_out::WayOut;

pub const WHEN_THE_TRASH_FREES: &str =
    "What goes to the Trash frees its space only when the Trash is emptied.";

const USE_APPLY: &str = "Nothing was removed. Use --apply to remove.\n";
const USE_APPLY_FOR_GOOD: &str =
    "Nothing was removed. Use --apply to remove what is selected for good.\n";
const USE_APPLY_TO_MOVE: &str =
    "Nothing was moved. Use --apply to move what is selected to the Trash.\n";
const USE_APPLY_FOR_BOTH: &str = "Nothing was removed. Use --apply to remove what is selected, or move it to the Trash where the list says so.\n";
const USE_APPLY_FOR_TASKS: &str = "Nothing was done. Use --apply to do the selected tasks.\n";

pub struct Fates<'findings> {
    pub for_good: Vec<&'findings Item>,
    pub to_the_trash: Vec<&'findings Item>,
    way_of_the_tool: WayOut,
}

impl<'findings> Fates<'findings> {
    pub fn read(findings: &'findings Findings) -> Self {
        let ticked: Vec<&Item> = findings.iterate_ticked().collect();
        let folders: HashSet<&Path> = ticked
            .iter()
            .filter_map(|item| find_trashed(item))
            .collect();
        let goes_there = |item: &&Item| {
            let mut around = item.find_path().into_iter().flat_map(Path::ancestors);
            around.any(|folder| folders.contains(folder))
        };
        let (to_the_trash, for_good) = ticked.into_iter().partition(goes_there);
        Self {
            for_good,
            to_the_trash,
            way_of_the_tool: findings.way_out,
        }
    }

    pub fn choose_way_out(&self) -> WayOut {
        if self.way_of_the_tool.is_about_tasks() {
            return WayOut::ByTasks;
        }
        match (self.for_good.is_empty(), self.to_the_trash.is_empty()) {
            (_, true) => WayOut::ForGood,
            (true, false) => WayOut::ToTheTrash,
            (false, false) => WayOut::InTwoWays,
        }
    }
}

pub fn advise_to_apply(findings: &Findings) -> &'static str {
    match Fates::read(findings).choose_way_out() {
        WayOut::ForGood if are_installers(findings) => USE_APPLY_FOR_GOOD,
        WayOut::ForGood => USE_APPLY,
        WayOut::ToTheTrash => USE_APPLY_TO_MOVE,
        WayOut::InTwoWays => USE_APPLY_FOR_BOTH,
        WayOut::ByTasks => USE_APPLY_FOR_TASKS,
    }
}

fn are_installers(findings: &Findings) -> bool {
    let mut ticked = findings.iterate_ticked();
    ticked.any(|item| item.tool == Tool::Installer)
}

pub fn goes_to_the_trash(item: &Item) -> bool {
    find_trashed(item).is_some()
}

fn find_trashed(item: &Item) -> Option<&Path> {
    match &item.target {
        Target::Path {
            path,
            method: Method::Trash,
            ..
        } => Some(path),
        Target::Path { .. }
        | Target::Owner { .. }
        | Target::Docker { .. }
        | Target::Report { .. } => None,
    }
}
