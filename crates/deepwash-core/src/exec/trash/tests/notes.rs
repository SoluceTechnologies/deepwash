use std::cell::Cell;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use super::fixtures::Scene;
use crate::exec::removal::race::{Step, interfere};
use crate::exec::trash::linux::explain_note;
use crate::exec::trash::{Trash, TrashError};

const NAME_TOO_LONG: i32 = 36;
const NOTE: &str = "setup.pkg.trashinfo";
const OF_ANOTHER_PROGRAM: &str = "[Trash Info]\nPath=/another\n";

fn locate_note(scene: &Scene) -> PathBuf {
    scene.place.join("info").join(NOTE)
}

fn replace(note: &Path) {
    fs::write(note.with_extension("new"), OF_ANOTHER_PROGRAM).unwrap();
    fs::rename(note.with_extension("new"), note).unwrap();
}

#[test]
fn a_note_that_another_program_took_away_is_written_again() {
    let scene = Scene::new();
    let note = locate_note(&scene);
    let place = scene
        .take_with_interference(Step::CheckingNote, move || fs::remove_file(note).unwrap())
        .unwrap();
    assert_eq!(fs::read_to_string(place).unwrap(), "content");
    let path = format!("Path={}\n", scene.file.display());
    assert!(scene.read_note("setup.pkg").contains(&path));
    assert_eq!(scene.list("info"), [NOTE]);
}

#[test]
fn a_note_that_goes_just_after_the_first_look_is_written_again() {
    let scene = Scene::new();
    let (note, cleared) = (locate_note(&scene), scene.clear(&scene.file));
    let mut looks = 0;
    let change = move |step| {
        looks += usize::from(step == Step::CheckingNote);
        if step == Step::CheckingNote && looks == 2 {
            fs::remove_file(&note).unwrap();
        }
    };
    let (outcome, reached) = interfere(change, || Trash::at(&scene.place).take(&cleared));
    outcome.unwrap();
    let looks = reached.iter().filter(|step| **step == Step::CheckingNote);
    assert_eq!(looks.count(), 4);
    assert!(scene.read_note("setup.pkg").contains("setup.pkg\n"));
}

#[test]
fn a_name_that_leaves_no_room_for_its_note_says_so() {
    let too_long = io::Error::from_raw_os_error(NAME_TOO_LONG);
    let error = explain_note(Path::new("/home/me/letter"), too_long);
    assert!(matches!(error, TrashError::NotAccepted { .. }), "{error}");
    assert!(error.to_string().contains("Shorten its name"), "{error}");
}

#[test]
fn an_item_whose_note_became_the_one_of_another_program_is_given_back() {
    let scene = Scene::new();
    let note = locate_note(&scene);
    let error = scene
        .take_with_interference(Step::CheckingNote, move || replace(&note))
        .unwrap_err();
    assert!(matches!(error, TrashError::NotAccepted { .. }), "{error}");
    assert!(error.to_string().contains("another program"), "{error}");
    assert_eq!(fs::read_to_string(&scene.file).unwrap(), "content");
    assert!(scene.list("files").is_empty());
    assert_eq!(scene.read_note("setup.pkg"), OF_ANOTHER_PROGRAM);
}

#[test]
fn an_item_whose_note_goes_again_and_again_is_given_back() {
    let scene = Scene::new();
    let (note, cleared) = (locate_note(&scene), scene.clear(&scene.file));
    let times = Rc::new(Cell::new(0));
    let counted = Rc::clone(&times);
    let change = move |step| {
        if step == Step::CheckingNote {
            counted.set(counted.get() + 1);
            fs::remove_file(&note).unwrap();
        }
    };
    let (outcome, _) = interfere(change, || Trash::at(&scene.place).take(&cleared));
    let error = outcome.unwrap_err();
    assert!(matches!(error, TrashError::NotAccepted { .. }), "{error}");
    assert!((2..10).contains(&times.get()), "{}", times.get());
    scene.assert_nothing_went();
}

#[test]
fn the_note_of_another_program_is_never_removed() {
    let scene = Scene::new();
    let letter = scene.home.create_file("Downloads/letter");
    let (file, note) = (scene.file.clone(), locate_note(&scene));
    let cleared = scene.clear(&file);
    let change = move |step| match step {
        Step::ComparingAgain => fs::rename(&letter, &file).unwrap(),
        Step::RemovingNote => replace(&note),
        _ => {}
    };
    let (outcome, reached) = interfere(change, || Trash::at(&scene.place).take(&cleared));
    assert!(reached.contains(&Step::RemovingNote));
    outcome.unwrap_err();
    assert_eq!(scene.read_note("setup.pkg"), OF_ANOTHER_PROGRAM);
}

#[test]
fn a_note_of_something_else_is_named_when_the_item_cannot_go_back() {
    let scene = Scene::new();
    let (file, note) = (scene.file.clone(), locate_note(&scene));
    let cleared = scene.clear(&file);
    let change = move |step| match step {
        Step::CheckingNote => replace(&note),
        Step::GivingBack => fs::write(&file, "another").unwrap(),
        _ => {}
    };
    let (outcome, _) = interfere(change, || Trash::at(&scene.place).take(&cleared));
    let error = outcome.unwrap_err();
    assert!(matches!(error, TrashError::Unclear { .. }), "{error}");
    let expected = "the note there belongs to something else";
    assert!(error.to_string().contains(expected), "{error}");
    assert_eq!(scene.read_note("setup.pkg"), OF_ANOTHER_PROGRAM);
}
