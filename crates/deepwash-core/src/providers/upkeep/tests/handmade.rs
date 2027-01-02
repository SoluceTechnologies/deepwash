use std::ffi::OsStr;
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::PathBuf;

use super::computer::TestComputer;
use crate::journal::Outcome;
use crate::model::{Item, Risk, Selection, State};
use crate::safety::Guard;

const TASK: &str = "file-types";
const MADE_BY_THE_PROGRAM: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<mime-type xmlns="http://www.freedesktop.org/standards/shared-mime-info" type="application/x-acme">
  <!--Created automatically by update-mime-database. DO NOT EDIT!-->
  <glob pattern="*.acme"/>
</mime-type>
"#;
const HANDMADE: &str = "<mime-type type='application/x-acme'><comment>Mine</comment></mime-type>";
const PACKAGE: &str = r#"<mime-info xmlns="http://www.freedesktop.org/standards/shared-mime-info">
  <!-- acme -- and more -->
  <mime-type type="application/x-acme"><glob pattern="*.acme"/></mime-type>
</mime-info>"#;

fn with_a_package() -> TestComputer {
    let computer = TestComputer::with_a_new_file_type();
    fs::write(computer.find_types().join("packages/acme.xml"), PACKAGE).unwrap();
    computer
}

fn add(computer: &TestComputer, name: impl AsRef<OsStr>, content: &str) -> PathBuf {
    let file = computer.find_types().join(name.as_ref());
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(&file, content).unwrap();
    file
}

fn explain_why_it_stays(item: &Item) -> &str {
    match &item.state {
        State::Skipped(reason) => &reason.text,
        other => panic!("{other:?}"),
    }
}

fn check_that_nobody_can_choose_it(computer: &mut TestComputer, expected: &str) {
    computer.scan();
    let item = computer.find(TASK);
    let reason = explain_why_it_stays(item);
    assert!(reason.contains(expected), "{expected}: {reason}");
    assert!(
        reason.contains("not made by update-mime-database"),
        "{reason}"
    );
    assert!(!item.preselected && item.target.find_command_line().is_some());
    let plan = &computer.workshop.plan;
    let mut selection = Selection::preselected(plan);
    let refused = selection.tick_what_may_go(plan, &[TASK.to_string()]);
    assert_eq!(refused.len(), 1);
    assert!(computer.make_guard().still_ok(computer.find(TASK)).is_err());
}

#[test]
fn files_of_the_program_itself_change_no_choice() {
    let mut computer = with_a_package();
    for name in [
        "application/x-acme.xml",
        "chemical/x-old.xml",
        "image/x-old.xml.new",
    ] {
        add(&computer, name, MADE_BY_THE_PROGRAM);
    }
    add(&computer, "application/notes.txt", "mine");
    add(&computer, "globs2", "# made by the program");
    computer.scan();
    let item = computer.find(TASK);
    assert!(item.preselected && item.risk == Risk::Safe, "{item:?}");
    let applied = computer.apply(&[]);
    assert_eq!(*applied.outcome(TASK), Outcome::Removed);
}

#[test]
fn a_handmade_file_keeps_the_task_away_whether_a_package_explains_it_or_not() {
    for name in [
        "application/x-acme.xml",
        "application/x-acme.xml.new",
        "application/x-mine.xml",
        "chemical/x-mine.xml",
        "a folder that nobody knows/x-mine.xml",
    ] {
        let mut computer = with_a_package();
        let file = add(&computer, name, HANDMADE);
        check_that_nobody_can_choose_it(&mut computer, file.to_str().unwrap());
        assert_eq!(fs::read_to_string(file).unwrap(), HANDMADE);
    }
}

#[test]
fn how_many_more_there_are_is_told() {
    let mut computer = with_a_package();
    for number in 0..12 {
        add(&computer, format!("image/x-{number:02}.xml"), HANDMADE);
    }
    check_that_nobody_can_choose_it(&mut computer, "image/x-00.xml");
    let reason = explain_why_it_stays(computer.find(TASK));
    assert!(
        reason.contains("x-00.xml' and 11 other files were not made by"),
        "{reason}"
    );
}

#[test]
fn a_link_an_unreadable_file_and_a_name_that_is_no_text_keep_it_away_as_well() {
    let mut linked_file = with_a_package();
    let elsewhere = add(&linked_file, "elsewhere", MADE_BY_THE_PROGRAM);
    fs::create_dir(linked_file.find_types().join("image")).unwrap();
    symlink(
        &elsewhere,
        linked_file.find_types().join("image/x-acme.xml"),
    )
    .unwrap();
    check_that_nobody_can_choose_it(&mut linked_file, "image/x-acme.xml");

    let mut linked_folder = with_a_package();
    let elsewhere = linked_folder.workshop.home.path("pictures");
    fs::create_dir_all(&elsewhere).unwrap();
    symlink(&elsewhere, linked_folder.find_types().join("image")).unwrap();
    check_that_nobody_can_choose_it(&mut linked_folder, "mime/image");

    let mut without_text = with_a_package();
    add(
        &without_text,
        OsStr::from_bytes(b"image/x-\xff.xml"),
        HANDMADE,
    );
    check_that_nobody_can_choose_it(&mut without_text, "image/x-");

    let mut closed = with_a_package();
    let file = add(&closed, "image/x-closed.xml", MADE_BY_THE_PROGRAM);
    fs::set_permissions(&file, fs::Permissions::from_mode(0o000)).unwrap();
    if fs::read(&file).is_err() {
        check_that_nobody_can_choose_it(&mut closed, "image/x-closed.xml");
    }
}

#[test]
fn a_file_that_appears_after_the_list_stops_the_command() {
    let mut computer = with_a_package();
    computer.scan();
    assert!(computer.find(TASK).preselected);
    let file = add(&computer, "image/x-mine.xml", HANDMADE);
    let applied = computer.apply(&[]);
    let reason = applied.explain_skip(TASK);
    assert!(reason.contains("image/x-mine.xml"), "{reason}");
    assert_eq!(fs::read_to_string(file).unwrap(), HANDMADE);
    assert_eq!(computer.system.read("updated.log"), "");
}
