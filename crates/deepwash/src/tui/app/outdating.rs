use std::collections::HashSet;
use std::path::{Path, PathBuf};

use deepwash_core::journal::Outcome;
use deepwash_core::model::Tool;

use super::App;
use crate::run::list_tools_with_a_wrong_total;
use crate::tui::message::Effect;
use crate::tui::removal::Removal;

pub struct Places {
    themselves: HashSet<PathBuf>,
    around: HashSet<PathBuf>,
}

impl Places {
    fn find(removal: &Removal, is_wanted: fn(&Outcome) -> bool) -> Self {
        let themselves: HashSet<PathBuf> = removal.iterate_paths(is_wanted).collect();
        let around = themselves.iter().flat_map(|path| path.ancestors().skip(1));
        Self {
            around: around.map(Path::to_path_buf).collect(),
            themselves,
        }
    }

    pub fn are_none(&self) -> bool {
        self.themselves.is_empty()
    }

    pub fn cover(&self, path: &Path) -> bool {
        let mut from_here_up = path.ancestors();
        from_here_up.any(|folder| self.themselves.contains(folder))
    }

    pub fn concern(&self, path: &Path) -> bool {
        self.around.contains(path) || self.cover(path)
    }
}

fn is_gone(outcome: &Outcome) -> bool {
    matches!(outcome, Outcome::Removed | Outcome::Trashed)
}

fn may_have_changed_something(outcome: &Outcome) -> bool {
    !matches!(outcome, Outcome::Skipped(_))
}

impl App {
    pub(super) fn note_what_is_outdated(&mut self, removal: &Removal) {
        let own = removal.approved.tool;
        let gone = Places::find(removal, is_gone);
        let changed = Places::find(removal, may_have_changed_something);
        for tool in Tool::ALL.into_iter().filter(|tool| *tool != own) {
            let list = self.list_of_mut(tool);
            list.forget_what_is_in(&gone);
            list.is_outdated |= list.may_hold_one_of(&changed);
        }
        if removal.fills_the_trash() && !self.is_new(Tool::Clean) {
            self.list_of_mut(Tool::Clean).is_outdated = true;
        }
        let has_changed_something = removal
            .iterate_outcomes()
            .any(|(_, outcome)| may_have_changed_something(outcome));
        self.explorer.is_outdated |= has_changed_something;
        for tool in Tool::ALL {
            if self.list_of(tool).is_outdated {
                self.overview.forget_total(tool);
            }
        }
        for tool in list_tools_with_a_wrong_total(own) {
            self.overview.forget_total(*tool);
        }
        let gone: Vec<PathBuf> = gone.themselves.into_iter().collect();
        let root = self.explorer.root.clone();
        self.explorer.marks.forget_what_went(&root, &gone);
    }

    pub(super) fn scan_what_is_outdated(&mut self) -> Vec<Effect> {
        let mut effects = Vec::new();
        for tool in Tool::ALL {
            if self.list_of(tool).is_outdated {
                effects.extend(self.start_scan_of(tool));
            }
        }
        effects
    }
}
