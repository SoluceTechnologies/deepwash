use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use super::planting::{Planted, plant_book};
use super::{load_book, read_wrong_rule, write_for_every_system};
use crate::journal::Outcome;
use crate::model::{Item, Method, Selection};
use crate::providers::caches::tests::removal::Removal;
use crate::rules::RuleBook;
use crate::safety::System;

const RULES_IN_ONE_HOME: usize = 50;

fn read_files(folder: &Path, files: &mut BTreeMap<PathBuf, Vec<u8>>) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            read_files(&path, files);
        } else {
            let text = fs::read(&path).unwrap();
            files.insert(path, text);
        }
    }
}

pub fn find_what_goes_wrong_in_a_removal(book: &RuleBook) -> Vec<String> {
    let parts = book.split(RULES_IN_ONE_HOME).into_iter();
    parts
        .flat_map(|part| remove_everything(Box::leak(Box::new(part))))
        .collect()
}

fn remove_everything(book: &'static RuleBook) -> Vec<String> {
    let mut removal = Removal::prepare(book, System::CURRENT);
    let home = removal.workshop.home.clone();
    let planted = plant_book(&home, book);
    let mut expected = BTreeMap::new();
    read_files(&home, &mut expected);
    let mut found = Vec::new();
    let applied = removal.remove(|plan| {
        let ids: Vec<String> = plan.items.iter().map(|item| item.id.clone()).collect();
        let mut selection = Selection::default();
        let refused = selection.tick_what_may_go(plan, &ids).into_iter();
        found.extend(refused.map(|(id, error)| format!("{id}: {error}")));
        selection
    });
    let removal = removal.cleaner;
    for (id, (outcome, _)) in &applied.outcomes {
        if let Outcome::Failed(reason) | Outcome::Skipped(reason) = outcome
            && Path::new(id).exists()
        {
            found.push(format!("{id}: {reason}"));
        }
    }
    let method = |place: &Planted| {
        let rule = book.find(&place.rule).unwrap();
        rule.choose_method(System::CURRENT)
    };
    let is_left = |place: &&Planted| match method(place) {
        Method::EmptyContents => fs::read_dir(&place.path).unwrap().count() > 0,
        Method::Delete | Method::Trash => place.path.exists(),
    };
    let left = planted.iter().filter(is_left);
    found.extend(left.map(|place| format!("{} is still there", place.path.display())));
    let removed: Vec<&Path> = removal
        .plan
        .items
        .iter()
        .filter_map(Item::find_path)
        .collect();
    expected.retain(|file, _| !removed.iter().any(|folder| file.starts_with(folder)));
    let mut after = BTreeMap::new();
    read_files(&home, &mut after);
    after.retain(|file, _| !file.starts_with(&removal.home.dirs.state));
    if after != expected {
        found.push("a file beside the caches is gone or changed".into());
    }
    found
}

#[test]
fn the_caches_go_and_every_file_beside_them_keeps_its_bytes() {
    let found = find_what_goes_wrong_in_a_removal(load_book());
    assert_eq!(found, Vec::<String>::new());
}

#[test]
fn a_match_inside_another_one_goes_with_it() {
    let book = read_wrong_rule(&write_for_every_system("~/.a/*/*', '~/.a/b"));
    let found = find_what_goes_wrong_in_a_removal(book);
    assert_eq!(found, Vec::<String>::new());
}

#[test]
fn a_rule_that_the_gate_refuses_is_found() {
    for path in ["~/.ssh/keys", "~/.cache/.gnupg"] {
        let wrong = read_wrong_rule(&write_for_every_system(path));
        assert!(!find_what_goes_wrong_in_a_removal(wrong).is_empty());
    }
}
