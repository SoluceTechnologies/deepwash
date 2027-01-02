use std::fs;

use super::fixtures::Scene;
use crate::exec::removal::race::{Step, interfere};
use crate::exec::trash::{Trash, TrashError};
use crate::safety::Refusal;

fn is_a_replacement(error: &TrashError) -> bool {
    matches!(error, TrashError::Refused(Refusal::Replaced { .. }))
}

#[test]
fn a_file_swapped_at_any_step_stays_and_leaves_no_note() {
    for step in [Step::OpeningItem, Step::ComparingAgain, Step::MovingToTrash] {
        let scene = Scene::new();
        let letter = scene.home.create_file("Downloads/letter");
        fs::write(&letter, "the only copy").unwrap();
        let (file, kept) = (scene.file.clone(), scene.home.path("Downloads/kept"));
        let kept_too = kept.clone();
        let outcome = scene.take_with_interference(step, move || {
            fs::rename(&file, &kept_too).unwrap();
            fs::rename(&letter, &file).unwrap();
        });
        let error = outcome.unwrap_err();
        assert!(is_a_replacement(&error), "{step:?}: {error}");
        assert_eq!(fs::read_to_string(&scene.file).unwrap(), "the only copy");
        assert_eq!(fs::read_to_string(&kept).unwrap(), "content");
        assert!(scene.list("files").is_empty(), "{step:?}");
        assert!(scene.list("info").is_empty(), "{step:?}");
    }
}

#[test]
fn what_cannot_be_given_back_keeps_its_note_and_is_named() {
    let scene = Scene::new();
    let letter = scene.home.create_file("Downloads/letter");
    fs::write(&letter, "the only copy").unwrap();
    let file = scene.file.clone();
    let cleared = scene.clear(&file);
    let change = move |step| match step {
        Step::MovingToTrash => {
            fs::rename(&file, file.with_file_name("kept")).unwrap();
            fs::rename(&letter, &file).unwrap();
        }
        Step::GivingBack => fs::write(&file, "came back").unwrap(),
        _ => {}
    };
    let (outcome, _) = interfere(change, || Trash::at(&scene.place).take(&cleared));
    let error = outcome.unwrap_err();
    assert!(matches!(error, TrashError::Unclear { .. }), "{error}");
    assert!(error.to_string().contains("in the Trash as 'setup.pkg'"));
    let trashed = scene.place.join("files/setup.pkg");
    assert_eq!(fs::read_to_string(trashed).unwrap(), "the only copy");
    assert_eq!(fs::read_to_string(&scene.file).unwrap(), "came back");
    assert_eq!(scene.list("info"), ["setup.pkg.trashinfo"]);
}

#[test]
fn a_parent_swapped_later_never_leads_to_another_file() {
    for step in [Step::WritingNote, Step::ComparingAgain, Step::MovingToTrash] {
        let scene = Scene::new();
        let precious = scene.home.create_file("precious/setup.pkg");
        let parent = scene.file.parent().unwrap().to_path_buf();
        let outside = precious.parent().unwrap().to_path_buf();
        let outcome = scene.take_with_interference(step, move || {
            fs::rename(&parent, parent.with_file_name("moved-away")).unwrap();
            std::os::unix::fs::symlink(&outside, &parent).unwrap();
        });
        let place = outcome.unwrap();
        assert_eq!(fs::read_to_string(&precious).unwrap(), "content");
        assert!(place.exists() && precious.exists(), "{step:?}");
        let moved_away = scene.home.path("Downloads/moved-away");
        assert_eq!(fs::read_dir(moved_away).unwrap().count(), 0);
    }
}

#[test]
fn a_trash_swapped_for_a_link_never_leads_elsewhere() {
    for step in [Step::WritingNote, Step::ComparingAgain, Step::MovingToTrash] {
        let scene = Scene::new();
        let elsewhere = scene.home.create_folder("elsewhere");
        for folder in ["files", "info"] {
            fs::create_dir(elsewhere.join(folder)).unwrap();
        }
        let (place, old) = (scene.place.clone(), scene.home.path("old-trash"));
        let (old_too, outside) = (old.clone(), elsewhere.clone());
        let outcome = scene.take_with_interference(step, move || {
            fs::rename(&place, &old_too).unwrap();
            std::os::unix::fs::symlink(&outside, &place).unwrap();
        });
        outcome.unwrap();
        assert_eq!(
            fs::read_to_string(old.join("files/setup.pkg")).unwrap(),
            "content"
        );
        assert!(old.join("info/setup.pkg.trashinfo").exists());
        for folder in ["files", "info"] {
            assert_eq!(fs::read_dir(elsewhere.join(folder)).unwrap().count(), 0);
        }
    }
}

#[test]
fn a_trash_emptied_by_another_program_meanwhile_refuses_the_file() {
    for step in [Step::WritingNote, Step::MovingToTrash] {
        let scene = Scene::new();
        let place = scene.place.clone();
        let outcome = scene.take_with_interference(step, move || {
            fs::remove_dir_all(&place).unwrap();
        });
        let error = outcome.unwrap_err();
        assert!(matches!(error, TrashError::NotMoved { .. }), "{error}");
        assert_eq!(fs::read_to_string(&scene.file).unwrap(), "content");
    }
}

#[test]
fn a_name_taken_at_the_last_moment_is_not_overwritten() {
    let scene = Scene::new();
    let files = scene.place.join("files");
    let taken = files.join("setup.pkg");
    let taken_too = taken.clone();
    let place = scene
        .take_with_interference(Step::MovingToTrash, move || {
            fs::write(&taken_too, "of somebody else").unwrap();
        })
        .unwrap();
    assert_eq!(place, files.join("setup.pkg.2"));
    assert_eq!(fs::read_to_string(&taken).unwrap(), "of somebody else");
    assert_eq!(scene.list("info"), ["setup.pkg.2.trashinfo"]);
}
