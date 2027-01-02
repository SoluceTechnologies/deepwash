use std::fs::{self, Permissions};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};

use super::fixtures::{FOLDERS, Scene};
use crate::exec::trash::{Trash, TrashError};
use crate::platform::{is_root_user, metadata};
use crate::safety::Refusal;
use crate::safety::tests::fixtures::report_not_run;

fn expect_refusal(scene: &Scene, reason: &str) {
    let trash = Trash::at(&scene.place);
    let identity = metadata(&scene.file).unwrap().identity;
    let forecast = trash.explain_why_it_stays(&scene.file, &identity).unwrap();
    let error = scene.take(&scene.file).unwrap_err();
    assert!(matches!(error, TrashError::NotAccepted { .. }), "{error}");
    assert!(error.to_string().contains(reason), "{error}");
    assert_eq!(forecast, error.to_string());
    assert_eq!(fs::read_to_string(&scene.file).unwrap(), "content");
}

#[test]
fn a_trash_that_is_a_link_is_refused() {
    for folder in FOLDERS {
        let scene = Scene::new();
        scene.make_trash();
        let linked = scene.place.join(folder);
        let linked = PathBuf::from(linked.to_str().unwrap().trim_end_matches('/'));
        let elsewhere = scene.home.path("elsewhere");
        fs::rename(&linked, &elsewhere).unwrap();
        symlink(&elsewhere, &linked).unwrap();
        expect_refusal(&scene, "is a link or a file, and not a folder");
        for inside in ["", "files", "info"] {
            let inside = elsewhere.join(inside);
            let entries = fs::read_dir(inside).into_iter().flatten();
            let files = entries.filter(|entry| entry.as_ref().unwrap().path().is_file());
            assert_eq!(files.count(), 0, "{folder}");
        }
    }
}

#[test]
fn a_trash_that_others_can_change_is_refused() {
    for folder in FOLDERS {
        for mode in [0o770, 0o702] {
            let scene = Scene::new();
            scene.make_trash();
            let folder = scene.place.join(folder);
            fs::set_permissions(&folder, Permissions::from_mode(mode)).unwrap();
            let shown = folder.to_str().unwrap().trim_end_matches('/');
            let advice = format!("chmod go-w '{shown}'");
            expect_refusal(&scene, &advice);
            assert!(scene.list("files").is_empty() && scene.list("info").is_empty());
        }
    }
}

#[test]
fn a_trash_that_belongs_to_another_account_is_refused() {
    if is_root_user() {
        return report_not_run("root owns the folders of the system");
    }
    let scene = Scene::new();
    let identity = metadata(&scene.file).unwrap().identity;
    for place in ["/usr", "/usr/share/deepwash-test/Trash"] {
        let trash = Trash::at(Path::new(place));
        let error = trash.take(&scene.clear(&scene.file)).unwrap_err();
        let message = error.to_string();
        assert!(message.contains("belongs to another account"), "{message}");
        let forecast = trash.explain_why_it_stays(&scene.file, &identity);
        assert_eq!(forecast, Some(message));
        assert!(scene.file.exists());
    }
}

#[test]
fn a_trash_that_cannot_be_written_to_is_refused() {
    if is_root_user() {
        return report_not_run("root writes everywhere");
    }
    let scene = Scene::new();
    scene.make_trash();
    let files = scene.place.join("files");
    fs::set_permissions(&files, Permissions::from_mode(0o500)).unwrap();
    expect_refusal(&scene, "cannot be used");
}

#[test]
fn the_trash_itself_and_what_is_in_it_or_around_it_stay() {
    let scene = Scene::new();
    scene.make_trash();
    let inside = scene
        .home
        .create_file(".local/share/Trash/files/old/letter");
    for (path, reason) in [
        (scene.place.as_path(), "or holds it"),
        (inside.parent().unwrap(), "already in the Trash"),
    ] {
        let error = scene.take(path).unwrap_err().to_string();
        assert!(error.contains(reason), "{error}");
        assert!(inside.exists());
    }
    let around = scene.place.parent().unwrap();
    let identity = metadata(around).unwrap().identity;
    let trash = Trash::at(&scene.place);
    let reason = trash.explain_why_it_stays(around, &identity).unwrap();
    assert!(reason.contains("or holds it"), "{reason}");
}

#[test]
fn a_replaced_file_is_not_moved() {
    let scene = Scene::new();
    let cleared = scene.clear(&scene.file);
    let other = scene.home.create_file("Downloads/letter");
    fs::rename(&other, &scene.file).unwrap();
    let error = Trash::at(&scene.place).take(&cleared).unwrap_err();
    assert!(
        matches!(error, TrashError::Refused(Refusal::Replaced { .. })),
        "{error}"
    );
    scene.assert_nothing_went();
    assert!(!scene.place.exists());
}

#[test]
fn the_note_is_removed_when_the_move_fails() {
    if is_root_user() {
        return report_not_run("root moves everything");
    }
    let scene = Scene::new();
    let folder = scene.file.parent().unwrap();
    fs::set_permissions(folder, Permissions::from_mode(0o500)).unwrap();
    let error = scene.take(&scene.file).unwrap_err();
    fs::set_permissions(folder, Permissions::from_mode(0o700)).unwrap();
    assert!(matches!(error, TrashError::NotMoved { .. }), "{error}");
    assert_eq!(scene.list(""), ["files", "info"]);
    scene.assert_nothing_went();
}

#[test]
fn another_filesystem_is_refused_and_the_file_stays() {
    let scene = Scene::new();
    let other = Path::new("/dev/shm");
    let is_other = metadata(other)
        .is_ok_and(|found| found.identity.volume != metadata(&scene.file).unwrap().identity.volume);
    if !is_other {
        return report_not_run("this computer has no second filesystem to write to");
    }
    let folder = tempfile::TempDir::new_in(other).unwrap();
    let place = folder.path().join("share/Trash");
    let cleared = scene.clear(&scene.file);
    let identity = metadata(&scene.file).unwrap().identity;
    for is_made in [false, true] {
        if is_made {
            fs::create_dir_all(place.join("files")).unwrap();
            fs::create_dir_all(place.join("info")).unwrap();
            for folder in ["", "files", "info"] {
                fs::set_permissions(place.join(folder), Permissions::from_mode(0o700)).unwrap();
            }
        }
        let trash = Trash::at(&place);
        let error = trash.take(&cleared).unwrap_err();
        assert!(
            matches!(error, TrashError::OtherFilesystem { .. }),
            "{error}"
        );
        assert!(error.to_string().contains("Use your file manager for it"));
        let forecast = trash.explain_why_it_stays(&scene.file, &identity);
        assert_eq!(forecast, Some(error.to_string()));
        assert_eq!(place.exists(), is_made);
        assert!(scene.file.exists());
    }
}
