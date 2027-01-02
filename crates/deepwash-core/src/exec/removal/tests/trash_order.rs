use std::fs;
use std::path::{Path, PathBuf};

use super::fixtures::Project;
use crate::exec::removal::race::{Step, interfere};
use crate::exec::removal::{RemovalError, remove_path};

const FILES: [&str; 4] = ["a", "b", "c", "deep/er/file"];

struct ATrash {
    project: Project,
    place: PathBuf,
}

impl ATrash {
    fn new() -> Self {
        let project = Project::new();
        let create = |name: &str| project.home.create_file(&format!("data/Trash/{name}"));
        for name in FILES {
            create(&format!("files/{name}"));
        }
        for name in ["a", "b", "c", "deep"] {
            create(&format!("info/{name}.trashinfo"));
        }
        create("directorysizes");
        create("expunged/old");
        let place = project.home.path("data/Trash");
        Self { project, place }
    }

    fn remove_with(&self, change: impl FnMut(Step) + 'static) -> Result<(), RemovalError> {
        let cleared = self.project.clear(&self.place);
        interfere(change, || remove_path(cleared)).0
    }
}

fn count(folder: &Path) -> usize {
    fs::read_dir(folder).map_or(0, Iterator::count)
}

#[test]
fn every_note_stays_until_the_last_file_of_the_trash_is_gone() {
    let trash = ATrash::new();
    let place = trash.place.clone();
    let change = move |step| {
        if place.join("files").exists() {
            assert_eq!(count(&place.join("info")), 4, "{step:?}");
            assert!(place.join("directorysizes").exists());
            assert!(place.join("expunged/old").exists());
        } else if count(&place.join("info")) > 0 {
            assert!(place.join("expunged/old").exists());
        }
    };
    trash.remove_with(change).unwrap();
    assert!(!trash.place.exists());
}

#[test]
fn what_another_program_throws_away_meanwhile_stays_with_its_note() {
    for step in [Step::EnteringSubfolder, Step::LeavingSubfolder] {
        for earliest in 0..4 {
            let trash = ATrash::new();
            let place = trash.place.clone();
            let mut left = earliest;
            let change = move |reached| {
                if reached != step || place.join("files/new").exists() {
                    return;
                }
                if left == 0 && place.join("info").exists() {
                    fs::create_dir_all(place.join("files")).unwrap();
                    fs::write(place.join("info/new.trashinfo"), "note").unwrap();
                    fs::write(place.join("files/new"), "the only copy").unwrap();
                }
                left = usize::saturating_sub(left, 1);
            };
            let outcome = trash.remove_with(change);
            let file = trash.place.join("files/new");
            let note = trash.place.join("info/new.trashinfo");
            assert_eq!(file.exists(), note.exists(), "{step:?} {earliest}");
            assert_eq!(outcome.is_err(), file.exists(), "{step:?} {earliest}");
        }
    }
}

#[test]
fn a_folder_that_only_looks_a_little_like_a_trash_goes_as_any_other() {
    let project = Project::new();
    project.home.create_file("projects/app/target/files/a");
    project.home.create_file("projects/app/target/b");
    project.remove_target().unwrap();
    assert!(!project.target.exists());
    let project = Project::new();
    project.home.create_file("projects/app/target/info/a");
    project.home.create_file("projects/app/target/files");
    project.remove_target().unwrap();
    assert!(!project.target.exists());
}

#[test]
fn a_trash_that_holds_only_notes_keeps_the_note_of_what_arrives() {
    let project = Project::new();
    for name in ["info/a.trashinfo", "directorysizes", "expunged/old"] {
        project.home.create_file(&format!("data/Trash/{name}"));
    }
    let place = project.home.path("data/Trash");
    let arrives = place.clone();
    let mut is_first = true;
    let change = move |step| {
        if step == Step::EnteringSubfolder && is_first {
            is_first = false;
            fs::create_dir(arrives.join("files")).unwrap();
            fs::write(arrives.join("files/new"), "the only copy").unwrap();
            fs::write(arrives.join("info/new.trashinfo"), "note").unwrap();
        }
    };
    let cleared = project.clear(&place);
    let error = interfere(change, || remove_path(cleared)).0.unwrap_err();
    assert!(error.to_string().contains("stays with its note"), "{error}");
    for name in [
        "files/new",
        "info/new.trashinfo",
        "directorysizes",
        "expunged/old",
    ] {
        assert!(place.join(name).exists(), "{name}");
    }
}
