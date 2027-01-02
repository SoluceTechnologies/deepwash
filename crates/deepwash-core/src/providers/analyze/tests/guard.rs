use std::fs::{self, File};
use std::path::Path;
use std::process::{Command, Stdio};

use super::fixtures::Scene;
use crate::model::{Method, Size};
use crate::platform::metadata;
use crate::safety::Guard;
use crate::safety::tests::fixtures::{link_to_folder, with_method};

fn see_old_films() -> Scene {
    let scene = Scene::new();
    scene.write("videos/2019/a.mkv", "first", 900);
    scene.write("videos/2019/deep/b.mkv", "second", 800);
    scene.write("videos/2019/deep/c.mkv", "third!", 20);
    scene.write("videos/2020/d.mkv", "fourth", 10);
    scene
}

fn write_with_the_date_of(file: &Path, text: &str) {
    let date = fs::metadata(file).unwrap().modified().unwrap();
    fs::write(file, text).unwrap();
    let file = File::options().write(true).open(file).unwrap();
    file.set_modified(date).unwrap();
}

#[test]
fn what_is_still_as_it_was_shown_may_go() {
    let scene = see_old_films();
    let link = scene.home.path("videos/latest");
    link_to_folder(&scene.home.path("videos/2020"), &link);
    for place in ["videos/2019", "videos/2020/d.mkv", "videos/latest"] {
        let mark = scene.mark(place);
        scene.write("videos/beside.txt", "new", 0);
        assert_eq!(scene.ask(&mark), Ok(()), "{place}");
    }
}

#[test]
fn a_folder_that_changed_since_it_was_shown_stays() {
    type Change = fn(&Scene);
    let changes: [(&str, Change); 8] = [
        ("one more file with an old date", |scene| {
            scene.write("videos/2019/deep/e.mkv", "", 900);
        }),
        ("one file less", |scene| {
            fs::remove_file(scene.home.path("videos/2019/a.mkv")).unwrap();
        }),
        ("one newer file", |scene| {
            scene.write("videos/2019/a.mkv", "first", 0);
        }),
        ("one byte more with the same date", |scene| {
            write_with_the_date_of(&scene.home.path("videos/2019/a.mkv"), "first.");
        }),
        ("an old file in the place of another one", |scene| {
            let file = scene.home.path("videos/2019/deep/b.mkv");
            let other = scene.write("elsewhere/letter", "unique", 800);
            fs::remove_file(&file).unwrap();
            fs::rename(other, file).unwrap();
        }),
        ("an empty folder", |scene| {
            scene.home.create_folder("videos/2019/deep/empty");
        }),
        ("another name", |scene| {
            let file = scene.home.path("videos/2019/deep/b.mkv");
            fs::rename(&file, file.with_file_name("z.mkv")).unwrap();
        }),
        ("another folder of the same name", |scene| {
            let folder = scene.home.path("videos/2019");
            fs::rename(&folder, scene.home.path("videos/moved")).unwrap();
            fs::rename(scene.home.path("videos/2020"), folder).unwrap();
        }),
    ];
    for (name, change) in changes {
        let scene = see_old_films();
        let mark = scene.mark("videos/2019");
        change(&scene);
        let reason = scene.ask(&mark).expect_err(name);
        assert!(reason.contains("changed since you saw it"), "{name}");
    }
}

#[test]
fn a_file_replaced_since_the_walk_stays() {
    let scene = see_old_films();
    let mark = scene.mark("videos/2020/d.mkv");
    let other = scene.write("elsewhere/letter", "unique", 10);
    let date = fs::metadata(&mark.path).unwrap().modified().unwrap();
    File::options()
        .write(true)
        .open(&other)
        .and_then(|file| file.set_modified(date))
        .unwrap();
    fs::rename(other, &mark.path).unwrap();
    scene.assert_refused(&mark, "changed since you saw it");
    let mark = scene.mark("videos/2020/d.mkv");
    fs::write(&mark.path, "edited").unwrap();
    scene.assert_refused(&mark, "changed since you saw it");
    let mark = scene.mark("videos/2020/d.mkv");
    fs::remove_file(&mark.path).unwrap();
    scene.assert_refused(&mark, "could not be looked at again");
}

#[test]
fn only_the_very_item_that_was_shown_is_accepted() {
    let scene = see_old_films();
    let (mark, other) = (scene.mark("videos/2019"), scene.mark("videos/2020"));
    let guard = scene.guard(std::slice::from_ref(&mark));
    let item = scene.describe(&mark);
    assert_eq!(guard.still_ok(&item), Ok(()));
    let mut larger = item.clone();
    larger.size = Size::Exact(1);
    let mut replaced = mark.clone();
    replaced.shown.identity = metadata(&other.path).unwrap().identity;
    for wrong in [
        scene.describe(&other),
        scene.describe(&replaced),
        with_method(item, Method::Delete),
        larger,
    ] {
        let reason = guard.still_ok(&wrong).unwrap_err();
        assert!(reason.contains("not what you selected"), "{reason}");
    }
}

#[test]
fn a_folder_in_which_a_program_runs_stays() {
    let scene = see_old_films();
    let (used, idle) = (scene.mark("videos/2019"), scene.mark("videos/2020"));
    let name = if cfg!(windows) { "cmd" } else { "cat" };
    let mut program = Command::new(name)
        .current_dir(scene.home.path("videos/2019/deep"))
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    let (refused, accepted) = (scene.ask(&used), scene.ask(&idle));
    program.kill().unwrap();
    program.wait().unwrap();
    assert!(refused.unwrap_err().contains("runs in it"));
    assert_eq!(accepted, Ok(()));
    assert_eq!(scene.ask(&used), Ok(()));
}

#[test]
fn nothing_goes_when_the_running_programs_are_not_known() {
    let scene = see_old_films();
    let mark = scene.mark("videos/2019");
    let reason = scene.ask_without_programs(&mark).unwrap_err();
    assert!(reason.contains("programs could not be listed"), "{reason}");
}

#[test]
fn a_run_that_was_stopped_lets_nothing_go() {
    let scene = see_old_films();
    for place in ["videos/2019", "videos/2020/d.mkv"] {
        let mark = scene.mark(place);
        scene.cancel.cancel();
        scene.assert_refused(&mark, "the run was stopped");
    }
}
