use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use super::planting::plant_book;
use super::{load_book, read_wrong_rule, write_for_every_system};
use crate::exec::apply_fixtures;
use crate::journal::Outcome;
use crate::model::{Item, Selection, Tool};
use crate::platform::RunningPrograms;
use crate::providers::CacheGuard;
use crate::providers::caches::surroundings::Surroundings;
use crate::providers::caches::tests::fixtures::Workshop;
use crate::providers::caches::tests::made_up_disk::MadeUpDisk;
use crate::rules::RuleBook;
use crate::safety::{Guard, System};

struct GuardInAMadeUpHome(CacheGuard);

impl Guard for GuardInAMadeUpHome {
    fn still_ok(&self, item: &Item) -> Result<(), String> {
        let surroundings = Surroundings {
            system: System::CURRENT,
            variables: &|_| None,
            disk: &MadeUpDisk::default(),
            read_programs: &|| Some(RunningPrograms::make_up(&[], &[])),
        };
        let answer = self.0.check(item, &surroundings);
        answer.map_err(|objection| objection.to_string())
    }
}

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

pub fn find_what_goes_wrong_in_a_removal(book: &'static RuleBook) -> Vec<String> {
    let mut removal = apply_fixtures::Workshop::new();
    let home = removal.home.dirs.home.clone();
    let mut workshop = Workshop::with_book(book, System::CURRENT);
    workshop.home.clone_from(&home);
    workshop.shown_home.clone_from(&home);
    let planted = plant_book(&home, book);
    let mut expected = BTreeMap::new();
    read_files(&home, &mut expected);
    removal.plan = workshop.scan();
    removal.guard_tool_with(Tool::Clean, GuardInAMadeUpHome(workshop.guard()));
    let ids: Vec<String> = removal
        .plan
        .items
        .iter()
        .map(|item| item.id.clone())
        .collect();
    let mut selection = Selection::default();
    let refused = selection.tick_what_may_go(&removal.plan, &ids).into_iter();
    let mut found: Vec<String> = refused
        .map(|(id, error)| format!("{id}: {error}"))
        .collect();

    let applied = removal.apply_selection(&selection, None, |_| {});

    for (id, (outcome, _)) in &applied.outcomes {
        if let Outcome::Failed(reason) | Outcome::Skipped(reason) = outcome
            && Path::new(id).exists()
        {
            found.push(format!("{id}: {reason}"));
        }
    }
    let left = planted.iter().filter(|place| place.path.exists());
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
