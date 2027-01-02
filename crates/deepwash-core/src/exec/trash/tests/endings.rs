use std::fs;

use super::fixtures::Scene;
use crate::exec::removal::race::Step;
use crate::exec::trash::TrashError;
use crate::safety::Refusal;

#[test]
fn a_file_that_only_disappeared_is_said_to_be_gone() {
    for step in [Step::ComparingAgain, Step::MovingToTrash] {
        let scene = Scene::new();
        let file = scene.file.clone();
        let change = move || fs::rename(&file, file.with_file_name("kept")).unwrap();
        let error = scene.take_with_interference(step, change).unwrap_err();
        assert!(
            matches!(error, TrashError::Refused(Refusal::Gone { .. })),
            "{step:?}: {error}"
        );
        assert!(scene.list("info").is_empty());
    }
}

#[test]
fn a_file_taken_out_of_the_trash_at_once_is_not_known() {
    let scene = Scene::new();
    let trashed = scene.place.join("files/setup.pkg");
    let error = scene
        .take_with_interference(Step::LookingAtWhatArrived, move || {
            fs::remove_file(trashed).unwrap();
        })
        .unwrap_err();
    assert!(matches!(error, TrashError::Unclear { .. }), "{error}");
    let message = error.to_string();
    assert!(message.contains("took it out of the Trash"), "{message}");
    assert!(!message.contains("took its place"), "{message}");
}

#[test]
fn a_file_that_cannot_be_looked_at_in_the_trash_is_not_known() {
    use std::os::unix::fs::PermissionsExt;

    if crate::platform::is_root_user() {
        return crate::safety::tests::fixtures::report_not_run("root reads everything");
    }
    let scene = Scene::new();
    let files = scene.place.join("files");
    let files_too = files.clone();
    let error = scene
        .take_with_interference(Step::LookingAtWhatArrived, move || {
            fs::set_permissions(files_too, fs::Permissions::from_mode(0o000)).unwrap();
        })
        .unwrap_err();
    fs::set_permissions(files, fs::Permissions::from_mode(0o700)).unwrap();
    assert!(matches!(error, TrashError::Unclear { .. }), "{error}");
    assert!(error.to_string().contains("cannot be read"), "{error}");
    assert_eq!(scene.list("info"), ["setup.pkg.trashinfo"]);
}

#[test]
fn left_where_it_is_is_only_said_of_the_file_that_was_shown() {
    let scene = Scene::new();
    let letter = scene.home.create_file("Downloads/letter");
    let (file, files) = (scene.file.clone(), scene.place.join("files"));
    let error = scene
        .take_with_interference(Step::MovingToTrash, move || {
            fs::rename(&letter, &file).unwrap();
            fs::remove_dir(&files).unwrap();
        })
        .unwrap_err();
    assert!(
        matches!(error, TrashError::Refused(Refusal::Replaced { .. })),
        "{error}"
    );
}
