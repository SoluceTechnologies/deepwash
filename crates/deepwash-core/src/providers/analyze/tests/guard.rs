use std::fs::{self, File, Permissions};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

use super::fixtures::{Scene, check_with};
use crate::exec::read_other_programs;
use crate::model::{Method, Size};
use crate::platform::{MadeUpProgram, RunningPrograms, is_root_user, metadata};
use crate::safety::tests::fixtures::{link_to_folder, report_not_run, with_method};
use crate::safety::{Guard, SecondLook};

const LONGER_THAN_A_TICK_OF_THE_DISK: Duration = Duration::from_millis(20);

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
fn what_is_written_during_the_last_questions_stays() {
    let scene = see_old_films();
    let mark = scene.mark("videos/2019");
    let answer = check_with(&scene, &mark, &|| {
        scene.write("videos/2019/deep/only-copy.txt", "unique", 0);
        read_other_programs()
    });
    let reason = answer.unwrap_err();
    assert!(reason.contains("changed since you saw it"), "{reason}");
}

#[test]
fn a_folder_in_which_deepwash_or_its_shell_works_stays() {
    let scene = see_old_films();
    for place in ["videos/2019", "videos/2019/deep"] {
        let shell = MadeUpProgram {
            working_folder: Some(scene.home.path("videos/2019/deep")),
            ..MadeUpProgram::named("bash")
        };
        let programs = || Some(RunningPrograms::make_up(&[], std::slice::from_ref(&shell)));
        let reason = check_with(&scene, &scene.mark(place), &programs).unwrap_err();
        assert!(reason.contains("bash works in it"), "{reason}");
        let beside = check_with(&scene, &scene.mark("videos/2020"), &programs);
        assert_eq!(beside, Ok(()));
    }
}

#[test]
fn git_that_tidies_up_after_a_commit_is_told_as_such() {
    let scene = see_old_films();
    for (name, expected) in [("git", "Try again in a moment"), ("vlc", "Close it")] {
        let program = MadeUpProgram {
            working_folder: Some(scene.home.path("videos/2019")),
            ..MadeUpProgram::named(name)
        };
        let programs = || {
            Some(RunningPrograms::make_up(
                std::slice::from_ref(&program),
                &[],
            ))
        };
        let reason = check_with(&scene, &scene.mark("videos/2019"), &programs).unwrap_err();
        assert!(reason.contains(expected), "{reason}");
    }
}

#[test]
fn a_file_that_got_its_old_length_and_date_back_is_noticed() {
    let scene = see_old_films();
    for place in ["videos/2019", "videos/2019/a.mkv"] {
        let mark = scene.mark(place);
        write_with_the_date_of(&scene.home.path("videos/2019/a.mkv"), "FIRST");
        scene.assert_refused(&mark, "changed since you saw it");
    }
}

#[test]
fn what_changed_on_the_way_is_known_after_the_move() {
    let scene = see_old_films();
    for place in ["videos/2019", "videos/2020/d.mkv"] {
        let mark = scene.mark(place);
        let guard = scene.guard(std::slice::from_ref(&mark));
        let item = scene.describe(&mark);
        let arrived = scene.home.create_folder("trash").join("arrived");
        fs::rename(&mark.path, &arrived).unwrap();
        assert_eq!(
            guard.look_where_it_arrived(&item, &arrived),
            SecondLook::AsBefore
        );
        if arrived.is_dir() {
            fs::write(arrived.join("deep/late.txt"), "").unwrap();
        } else {
            fs::write(&arrived, "edited").unwrap();
        }
        assert_eq!(
            guard.look_where_it_arrived(&item, &arrived),
            SecondLook::Changed
        );
        fs::rename(
            &arrived,
            scene
                .home
                .create_folder("done")
                .join(place.len().to_string()),
        )
        .unwrap();
    }
}

#[test]
fn a_second_look_that_was_not_possible_is_never_taken_for_unchanged() {
    if is_root_user() {
        return report_not_run("root reads every folder");
    }
    let scene = see_old_films();
    let mark = scene.mark("videos/2019");
    let guard = scene.guard(std::slice::from_ref(&mark));
    let item = scene.describe(&mark);
    let look = || guard.look_where_it_arrived(&item, &mark.path);
    let closed = scene.home.path("videos/2019/deep");
    fs::set_permissions(&closed, Permissions::from_mode(0o000)).unwrap();
    let seen = look();
    fs::set_permissions(&closed, Permissions::from_mode(0o755)).unwrap();
    assert_eq!(seen, SecondLook::NotPossible);
    assert_eq!(look(), SecondLook::AsBefore);
    let gone = scene.home.path("videos/gone");
    assert_eq!(
        guard.look_where_it_arrived(&item, &gone),
        SecondLook::NotPossible
    );
    scene.cancel.cancel();
    assert_eq!(look(), SecondLook::NotPossible);
}

#[test]
fn two_names_of_one_file_do_not_stand_in_the_way_of_each_other() {
    let scene = see_old_films();
    let (one, other) = (
        scene.home.path("videos/2019/a.mkv"),
        scene.home.path("videos/2020/z.mkv"),
    );
    fs::hard_link(&one, &other).unwrap();
    for place in ["videos/2020/z.mkv", "videos/2020"] {
        let mark = scene.mark(place);
        thread::sleep(LONGER_THAN_A_TICK_OF_THE_DISK);
        fs::rename(&one, one.with_extension("moved")).unwrap();
        assert_eq!(scene.ask(&mark), Ok(()), "{place}");
        let guard = scene.guard(std::slice::from_ref(&mark));
        let item = scene.describe(&mark);
        assert_eq!(
            guard.look_where_it_arrived(&item, &mark.path),
            SecondLook::AsBefore
        );
        fs::rename(one.with_extension("moved"), &one).unwrap();
        fs::write(&one, "another length").unwrap();
        scene.assert_refused(&mark, "changed since you saw it");
    }
}

#[test]
fn a_program_that_waits_and_was_only_started_from_there_is_told_as_such() {
    let scene = see_old_films();
    let waiting = MadeUpProgram {
        file: Some(scene.home.path("videos/2019/tool")),
        ..MadeUpProgram::named("tool")
    };
    let programs = || {
        Some(RunningPrograms::make_up(
            &[],
            std::slice::from_ref(&waiting),
        ))
    };
    let reason = check_with(&scene, &scene.mark("videos/2019"), &programs).unwrap_err();
    assert!(reason.contains("started from a file in it"), "{reason}");
    assert!(!reason.contains("another folder"), "{reason}");
}

#[test]
fn nothing_goes_when_the_running_programs_are_not_known() {
    let scene = see_old_films();
    let mark = scene.mark("videos/2019");
    let reason = check_with(&scene, &mark, &|| None).unwrap_err();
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
