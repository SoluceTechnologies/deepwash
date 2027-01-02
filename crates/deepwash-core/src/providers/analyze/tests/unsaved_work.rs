use std::fs;

use super::fixtures::Scene;
use crate::platform::metadata;

fn commit_a_project() -> Scene {
    let scene = Scene::new();
    scene.write("code/app/.gitignore", "target\n", 40);
    scene.write("code/app/src/main.rs", "fn main() {}", 30);
    scene.write("code/app/notes/plan.txt", "a plan", 30);
    scene.write("code/app/target/app", "built", 20);
    scene.commit_everything("code/app");
    scene
}

#[test]
fn a_repository_with_everything_committed_may_go() {
    let scene = commit_a_project();
    for place in ["code/app", "code", "code/app/src", "code/app/src/main.rs"] {
        assert_eq!(scene.ask(&scene.mark(place)), Ok(()), "{place}");
    }
}

#[test]
fn the_repositories_that_go_along_are_known() {
    let scene = commit_a_project();
    let repository = scene.home.path("code/app");
    for (place, expected) in [
        ("code", vec![repository.clone()]),
        ("code/app", vec![repository]),
        ("code/app/src", Vec::new()),
        ("code/app/src/main.rs", Vec::new()),
    ] {
        let mark = scene.mark(place);
        let guard = scene.guard(std::slice::from_ref(&mark));
        let found = guard.find_repositories(&scene.describe(&mark));
        assert_eq!(found, Ok(expected), "{place}");
    }
}

#[test]
fn a_repository_with_uncommitted_changes_stays() {
    type Change = fn(&Scene);
    let changes: [(&str, Change); 4] = [
        ("may not be committed", |scene| {
            scene.write("code/app/src/main.rs", "fn main() {1;}", 5);
        }),
        ("may not be committed", |scene| {
            scene.write("code/app/src/main.rs", "fn main() {1;}", 5);
            scene.git("code/app", &["add", "--all"]);
        }),
        ("may not be committed", |scene| {
            scene.write("code/app/src/main.rs", "fn main()  {}", 5);
            scene.git(
                "code/app",
                &["update-index", "--assume-unchanged", "src/main.rs"],
            );
        }),
        ("never added to Git", |scene| {
            scene.write("code/app/src/new.rs", "", 5);
        }),
    ];
    for (expected, change) in changes {
        let scene = commit_a_project();
        change(&scene);
        for place in ["code/app", "code"] {
            scene.assert_refused(&scene.mark(place), expected);
        }
        assert_eq!(scene.ask(&scene.mark("code/app/notes")), Ok(()));
    }
}

#[test]
fn a_changed_file_keeps_only_the_folders_around_it() {
    let scene = commit_a_project();
    scene.write("code/app/src/main.rs", "changed", 5);
    scene.write("code/app/src-old/film.mkv", "never added", 5);
    for place in ["code/app/src", "code/app/src/main.rs"] {
        scene.assert_refused(&scene.mark(place), "'src/main.rs'");
    }
    for place in ["code/app/notes", "code/app/src-old", "code/app/target"] {
        assert_eq!(scene.ask(&scene.mark(place)), Ok(()), "{place}");
    }
}

#[test]
fn a_file_deleted_from_a_repository_is_no_unsaved_work() {
    let scene = commit_a_project();
    fs::remove_file(scene.home.path("code/app/notes/plan.txt")).unwrap();
    assert_eq!(scene.ask(&scene.mark("code/app")), Ok(()));
}

#[test]
fn a_change_so_quick_that_the_dates_cannot_tell_it_counts_as_unsaved() {
    let scene = commit_a_project();
    let index = scene.home.path("code/app/.git/index");
    let file = fs::File::options().write(true).open(&index).unwrap();
    let date = metadata(&scene.home.path("code/app/src/main.rs")).unwrap();
    file.set_modified(date.modified).unwrap();
    scene.assert_refused(
        &scene.mark("code/app/src"),
        "run 'git status' there when nothing changed, then press r and select",
    );
}

#[test]
fn a_repository_inside_another_one_is_asked_on_its_own() {
    let scene = commit_a_project();
    scene.write("code/app/inner/a.txt", "a", 30);
    scene.commit_everything("code/app/inner");
    assert_eq!(scene.ask(&scene.mark("code/app")), Ok(()));
    scene.write("code/app/inner/a.txt", "b", 3);
    scene.assert_refused(&scene.mark("code/app"), "app/inner'");
}

#[test]
fn a_repository_that_cannot_answer_stays() {
    let scene = commit_a_project();
    fs::write(scene.home.path("code/app/.git/index"), "broken").unwrap();
    for place in ["code/app", "code/app/src"] {
        scene.assert_refused(&scene.mark(place), "Git could not say");
    }
    let scene = Scene::new();
    scene.write("code/new/a.txt", "a", 30);
    scene.git("code/new", &["init", "-q", "--template="]);
    scene.assert_refused(&scene.mark("code/new"), "nothing was committed yet");
    scene.git("code/new", &["add", "--all"]);
    scene.assert_refused(&scene.mark("code/new"), "nothing was committed yet");
}

#[test]
fn a_history_in_other_letters_is_never_passed_over_in_silence() {
    let scene = commit_a_project();
    scene.write("code/app/src/main.rs", "changed", 5);
    let history = scene.home.path("code/app/.git");
    fs::rename(&history, history.with_file_name(".GIT")).unwrap();
    assert!(scene.ask(&scene.mark("code/app")).is_err());
    let reason = scene.ask(&scene.mark("code/app/.GIT")).unwrap_err();
    assert!(reason.contains("history of a Git repository"), "{reason}");
}

#[test]
fn the_history_of_a_repository_never_goes_alone() {
    let scene = commit_a_project();
    for place in ["code/app/.git", "code/app/.git/objects"] {
        scene.assert_refused(&scene.mark(place), "history of a Git repository");
    }
}

#[test]
fn a_history_without_the_usual_name_stays() {
    let scene = commit_a_project();
    scene.git("code", &["clone", "-q", "--bare", "app", "backup"]);
    scene.write("code/notes/a.txt", "a", 30);
    scene.git(
        "code",
        &["init", "-q", "--separate-git-dir", "history", "notes"],
    );
    for (place, history) in [
        ("code/backup", "backup"),
        ("code/backup/objects", "backup"),
        ("code/history", "history"),
        ("code/history/refs", "history"),
    ] {
        let expected = format!("{history}' is the history of a Git repository");
        scene.assert_refused(&scene.mark(place), &expected);
    }
    scene.assert_refused(&scene.mark("code"), "is the history of a Git repository");
    assert_eq!(scene.ask(&scene.mark("code/app")), Ok(()));
}

#[test]
fn a_repository_that_other_working_folders_use_stays() {
    let scene = commit_a_project();
    scene.home.create_folder("elsewhere");
    let add = [
        "worktree",
        "add",
        "-q",
        "--detach",
        "../../elsewhere/second",
    ];
    scene.git("code/app", &add);
    for place in ["code/app", "code"] {
        scene.assert_refused(&scene.mark(place), "other working folders");
    }
    assert_eq!(scene.ask(&scene.mark("code/app/notes")), Ok(()));
}

#[test]
fn work_in_another_version_control_stays() {
    for mark in [".svn", ".hg"] {
        let scene = Scene::new();
        scene.write(&format!("code/old/{mark}/data"), "history", 30);
        scene.write("code/old/src/a.c", "a", 30);
        for place in ["code", "code/old", "code/old/src", "code/old/src/a.c"] {
            scene.assert_refused(&scene.mark(place), "is a working copy of");
        }
    }
}
