use std::collections::HashSet;
use std::path::Path;

use deepwash_core::model::{Item, Method, Target};

use super::Findings;

pub const WHEN_THE_TRASH_FREES: &str =
    "What goes to the Trash frees its space only when the Trash is emptied.";

pub struct Fates<'findings> {
    pub for_good: Vec<&'findings Item>,
    pub to_the_trash: Vec<&'findings Item>,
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
        }
    }

    pub fn are_only_the_trash(&self) -> bool {
        self.for_good.is_empty() && !self.to_the_trash.is_empty()
    }
}

fn find_trashed(item: &Item) -> Option<&Path> {
    match &item.target {
        Target::Path {
            path,
            method: Method::Trash,
            ..
        } => Some(path),
        Target::Path { .. } | Target::Owner { .. } | Target::Docker { .. } => None,
    }
}
