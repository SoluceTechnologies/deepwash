use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use deepwash_core::model::{Item, Size, add_sizes};
use deepwash_core::providers::analyze::{Marked, plan_removal};
use deepwash_core::scan::{EntryKind, FolderEntry, FolderState};

use super::{Listing, name_folder};
use crate::commands::Allowed;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    Awaited,
    MayGo,
    Refused(String),
}

#[derive(Debug)]
struct Choice {
    mark: Marked,
    answer: Answer,
    holds_a_repository: bool,
}

#[derive(Debug)]
pub struct Marks {
    pub total: Size,
    by_path: BTreeMap<PathBuf, Choice>,
    asked_about: Vec<Marked>,
}

impl Default for Marks {
    fn default() -> Self {
        Self {
            total: Size::Exact(0),
            by_path: BTreeMap::new(),
            asked_about: Vec::new(),
        }
    }
}

impl Choice {
    fn may_go(&self) -> bool {
        self.answer == Answer::MayGo
    }

    fn is_refused(&self) -> bool {
        matches!(self.answer, Answer::Refused(_))
    }
}

impl Marks {
    pub fn count(&self) -> usize {
        self.iterate_paths().count()
    }

    pub fn hold_a_repository(&self) -> bool {
        let mut choices = self.by_path.values();
        choices.any(|choice| choice.may_go() && choice.holds_a_repository)
    }

    pub fn is_waiting(&self) -> bool {
        let mut choices = self.by_path.values();
        choices.any(|choice| choice.answer == Answer::Awaited)
    }

    pub fn find_answer(&self, path: &Path, entry: &FolderEntry) -> Option<&Answer> {
        let choice = self.by_path.get(path)?;
        let is_same = choice.mark.shown.identity == entry.shown.as_ref()?.identity;
        is_same.then_some(&choice.answer)
    }

    pub fn holds(&self, path: &Path, entry: &FolderEntry) -> bool {
        self.find_answer(path, entry) == Some(&Answer::MayGo)
    }

    pub fn is_marked(&self, path: &Path) -> bool {
        self.by_path.get(path).is_some_and(Choice::may_go)
    }

    pub fn list(&self) -> Vec<Marked> {
        let choices = self.by_path.values().filter(|choice| choice.may_go());
        choices.map(|choice| choice.mark.clone()).collect()
    }

    pub fn list_with_the_awaited(&self) -> Vec<Marked> {
        let choices = self.by_path.values().filter(|choice| !choice.is_refused());
        choices.map(|choice| choice.mark.clone()).collect()
    }

    pub fn find_around<'path>(&self, path: &'path Path) -> Option<&'path Path> {
        let mut above = path.ancestors().skip(1);
        above.find(|folder| self.is_marked(folder))
    }

    pub fn iterate_paths(&self) -> impl Iterator<Item = &Path> {
        let choices = self.by_path.iter().filter(|(_, choice)| choice.may_go());
        choices.map(|(path, _)| path.as_path())
    }

    pub fn toggle(&mut self, root: &Path, path: PathBuf, entry: &FolderEntry) -> Option<Marked> {
        let is_chosen = matches!(
            self.find_answer(&path, entry),
            Some(Answer::Awaited | Answer::MayGo)
        );
        let mark = (!is_chosen).then(|| Marked::describe(&path, entry).ok());
        let mark = mark.flatten();
        match &mark {
            None => self.by_path.remove(&path),
            Some(mark) => self.by_path.insert(
                path,
                Choice {
                    mark: mark.clone(),
                    answer: Answer::Awaited,
                    holds_a_repository: false,
                },
            ),
        };
        self.add_up(root);
        let mark = mark.filter(|mark| !self.asked_about.contains(mark))?;
        self.asked_about.push(mark.clone());
        Some(mark)
    }

    pub fn settle(&mut self, root: &Path, mark: &Marked, answer: Result<Allowed, String>) -> bool {
        self.asked_about.retain(|asked| asked != mark);
        let choice = self.by_path.get_mut(&mark.path);
        let waits = |choice: &&mut Choice| choice.answer == Answer::Awaited && choice.mark == *mark;
        let Some(choice) = choice.filter(waits) else {
            return false;
        };
        choice.holds_a_repository = answer
            .as_ref()
            .is_ok_and(|allowed| allowed.holds_a_repository);
        choice.answer = match answer {
            Ok(_) => Answer::MayGo,
            Err(reason) => Answer::Refused(reason),
        };
        self.add_up(root);
        true
    }

    pub fn replace(&mut self, root: &Path, unchanged: &[Marked]) -> Vec<String> {
        self.retain(root, |choice| {
            !choice.is_refused() && unchanged.contains(&choice.mark)
        })
    }

    pub fn clear(&mut self) -> usize {
        let count = self.list_with_the_awaited().len();
        *self = Self {
            asked_about: std::mem::take(&mut self.asked_about),
            ..Self::default()
        };
        count
    }

    pub fn refresh(&mut self, root: &Path, listing: &Listing) -> Vec<String> {
        self.retain(root, |choice| {
            listing.problem.is_some() || may_stay(&choice.mark, listing)
        })
    }

    pub fn forget_what_went(&mut self, root: &Path, gone: &[PathBuf]) {
        self.retain(root, |choice| {
            !gone.iter().any(|gone| choice.mark.path.starts_with(gone))
        });
    }

    fn retain(&mut self, root: &Path, may_stay: impl Fn(&Choice) -> bool) -> Vec<String> {
        let mut dropped = Vec::new();
        self.by_path.retain(|path, choice| {
            let is_kept = may_stay(choice);
            if !is_kept && !choice.is_refused() {
                dropped.push(name_folder(path));
            }
            is_kept
        });
        self.add_up(root);
        dropped
    }

    fn add_up(&mut self, root: &Path) {
        let plan = plan_removal(root, &self.list());
        let items: Vec<&Item> = plan.items.iter().collect();
        self.total = add_sizes(&items);
    }
}

fn may_stay(mark: &Marked, listing: &Listing) -> bool {
    let Ok(inside) = mark.path.strip_prefix(&listing.folder) else {
        return true;
    };
    let mut names = inside.components();
    let Some(first) = names.next() else {
        return true;
    };
    let entry = listing.find(first.as_os_str());
    let Some(entry) = entry.and_then(|position| listing.entries.get(position)) else {
        return false;
    };
    if names.next().is_some() {
        return matches!(
            entry.kind,
            EntryKind::Folder(FolderState::Read | FolderState::PartlyRead)
        );
    }
    let latest = Marked::describe(&mark.path, entry);
    latest.is_ok_and(|latest| mark.is_unchanged(&latest))
}
