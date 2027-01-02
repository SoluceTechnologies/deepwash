use std::fs;
use std::path::Path;
use std::sync::Arc;

use super::fixtures::{Project, exists};
use super::interference::{interfere_once, remove_with_interference};
use crate::exec::removal::race::Step;
use crate::exec::removal::{RemovalError, remove_path};
use crate::model::{Item, Tool};
use crate::safety::Guard;

#[test]
fn a_protected_name_that_appears_after_the_inspection_stops_the_removal() {
    let project = Project::new();
    let key = project.target.join(".ssh/key");
    let new_key = key.clone();
    let outcome = remove_with_interference(&project, Step::OpeningItem, move || {
        create_key(&new_key);
    });
    assert!(
        matches!(&outcome, Err(RemovalError::NotRemoved { place, .. }) if place.ends_with(".ssh")),
        "{outcome:?}"
    );
    assert!(exists(&key));
    assert!(exists(&project.target.join("debug/app")));
}

#[test]
fn a_protected_name_that_appears_in_a_subfolder_stays() {
    let project = Project::new();
    let target = project.target.clone();
    let outcome = remove_with_interference(&project, Step::EnteringSubfolder, move || {
        for name in ["debug", "release", "empty"] {
            create_key(&target.join(name).join(".ssh/key"));
        }
    });
    let message = outcome.unwrap_err().to_string();
    assert!(message.contains("never removes"), "{message}");
    for name in ["debug", "release", "empty"] {
        assert!(exists(&project.target.join(name).join(".ssh/key")));
    }
}

struct GuardThatWatches;

impl Guard for GuardThatWatches {
    fn still_ok(&self, _item: &Item) -> Result<(), String> {
        Ok(())
    }

    fn list_beginnings_of_only_copies(&self, _item: &Item) -> Vec<String> {
        vec!["Patch".into()]
    }
}

fn remove_while(project: &Project, wanted: Step, change: impl FnOnce() + 'static) -> RemovalError {
    let gate = project.home.open_gate();
    let gate = gate.with_guard(Tool::Purge, Arc::new(GuardThatWatches));
    let cleared = gate.check(&project.home.describe(&project.target)).unwrap();
    interfere_once(cleared, wanted, change).unwrap_err()
}

#[test]
fn what_may_be_the_only_copy_keeps_the_item_whole_when_it_is_there_at_the_start() {
    let project = Project::new();
    let patch = project.target.join("patch1");
    let appeared = patch.clone();
    let error = remove_while(&project, Step::OpeningItem, move || {
        fs::write(&appeared, "content").unwrap();
    });
    assert!(matches!(error, RemovalError::Refused(_)), "{error:?}");
    let message = error.to_string();
    assert!(
        message.contains("it holds 'patch1', which may exist nowhere else"),
        "{message}"
    );
    assert!(exists(&patch) && exists(&project.target.join("debug/deps/app.o")));
}

#[test]
fn what_may_be_the_only_copy_stays_when_it_appears_in_the_middle() {
    for is_folder in [false, true] {
        let project = Project::new();
        let patch = project.target.join("PATCH-2");
        let appeared = patch.clone();
        let error = remove_while(&project, Step::LeavingSubfolder, move || {
            if is_folder {
                fs::create_dir(&appeared).unwrap();
            } else {
                fs::write(&appeared, "content").unwrap();
            }
        });
        assert!(
            matches!(&error, RemovalError::PartlyRemoved { place, .. } if *place == patch),
            "{error:?}"
        );
        assert!(
            error.to_string().contains("which may exist nowhere else"),
            "{error}"
        );
        assert!(!error.to_string().contains("permissions"), "{error}");
        assert!(exists(&patch));
    }
}

#[test]
fn a_deeper_name_does_not_keep_the_item() {
    let project = Project::new();
    project.home.create_file("projects/app/target/debug/patch1");
    let gate = project.home.open_gate();
    let gate = gate.with_guard(Tool::Purge, Arc::new(GuardThatWatches));
    let cleared = gate.check(&project.home.describe(&project.target)).unwrap();
    remove_path(cleared).unwrap();
    assert!(!exists(&project.target));
}

fn create_key(key: &Path) {
    fs::create_dir_all(key.parent().unwrap()).unwrap();
    fs::write(key, "content").unwrap();
}
