use std::fs;

use super::fixtures::Workshop;
use super::programs::WaitingProgram;
use crate::model::{Filters, Item, Target};
use crate::providers::ProjectGuard;
use crate::providers::projects::objection::Objection;
use crate::safety::Guard;

fn write_repository(workshop: &Workshop) {
    workshop.write("app/package.json");
    workshop.write("app/pyproject.toml");
    workshop.write("app/dist/bundle.js");
    workshop.write("app/.next/page.html");
    workshop.write("app/source/deep/__pycache__/module.pyc");
    workshop.start_repository("app", "dist\n.next\n__pycache__\n");
}

fn find_item(workshop: &Workshop, relative: &str) -> Item {
    let found = workshop.scan();
    let item = found.get(workshop, relative).clone();
    workshop.ask_guard(&item).unwrap();
    item
}

fn assert_refused(workshop: &Workshop, item: &Item, expected: &str) {
    let reason = workshop.ask_guard(item).unwrap_err();
    assert!(reason.contains(expected), "{reason}");
}

#[test]
fn a_file_tracked_meanwhile_refuses_the_removal() {
    let workshop = Workshop::new();
    write_repository(&workshop);
    let item = find_item(&workshop, "app/.next");
    workshop.git("app", &["add", "--force", ".next/page.html"]);
    assert_refused(&workshop, &item, "tracked by Git");
}

#[test]
fn a_folder_no_longer_ignored_refuses_the_removal() {
    let workshop = Workshop::new();
    write_repository(&workshop);
    let dist = find_item(&workshop, "app/dist");
    workshop.write_text("app/.gitignore", "");
    assert_refused(&workshop, &dist, "does not ignore");
}

#[test]
fn a_marker_that_vanished_refuses_the_removal() {
    let workshop = Workshop::new();
    write_repository(&workshop);
    let next = find_item(&workshop, "app/.next");
    let cache = find_item(&workshop, "app/source/deep/__pycache__");
    fs::remove_file(workshop.path("app/package.json")).unwrap();
    assert_refused(&workshop, &next, "nothing shows any more");
    workshop.ask_guard(&cache).unwrap();
    fs::remove_file(workshop.path("app/pyproject.toml")).unwrap();
    assert_refused(&workshop, &cache, "nothing shows any more");
}

#[test]
fn a_program_started_meanwhile_refuses_the_removal() {
    let workshop = Workshop::new();
    write_repository(&workshop);
    let item = find_item(&workshop, "app/source/deep/__pycache__");
    let program = WaitingProgram::start_in(&workshop.path("app"));
    assert_refused(&workshop, &item, "runs in this project");
    drop(program);
    workshop.ask_guard(&item).unwrap();
}

#[test]
fn a_repository_created_meanwhile_refuses_the_removal() {
    let workshop = Workshop::new();
    write_repository(&workshop);
    let item = find_item(&workshop, "app/.next");
    workshop.start_repository("app/.next", "");
    assert_refused(&workshop, &item, "Git repository of its own");
}

#[test]
fn a_cache_tag_that_changed_refuses_the_removal() {
    let workshop = Workshop::new();
    workshop.write_text("tool/output/CACHEDIR.TAG", super::fixtures::CACHE_TAG);
    let item = find_item(&workshop, "tool/output");
    workshop.write_text("tool/output/CACHEDIR.TAG", "Signature: none");
    assert_refused(&workshop, &item, "nothing shows any more");
}

#[test]
fn an_extra_name_needs_to_be_known_by_the_guard_too() {
    let mut workshop = Workshop::new();
    workshop.extra_names = vec!["generated".into()];
    workshop.write("app/go.mod");
    workshop.write("app/generated/code.go");
    let item = find_item(&workshop, "app/generated");
    workshop.extra_names.clear();
    assert_refused(&workshop, &item, "nothing shows any more");
}

#[test]
fn a_folder_that_is_gone_or_replaced_by_a_file_is_refused() {
    let workshop = Workshop::new();
    write_repository(&workshop);
    let item = find_item(&workshop, "app/.next");
    fs::remove_dir_all(workshop.path("app/.next")).unwrap();
    assert_refused(&workshop, &item, "could not be checked");
    workshop.write("app/.next");
    assert_refused(&workshop, &item, "nothing shows any more");
}

#[test]
fn unknown_running_programs_refuse_the_removal() {
    let workshop = Workshop::new();
    write_repository(&workshop);
    let item = find_item(&workshop, "app/.next");
    let refusal = workshop.guard().check(&item, &|| None);
    assert_eq!(refusal, Err(Objection::ProgramsUnknown));
}

#[test]
fn a_project_above_the_scanned_folder_or_the_repository_does_not_count() {
    let workshop = Workshop::new();
    workshop.write("pyproject.toml");
    workshop.write("scripts/tools/__pycache__/module.pyc");
    let mut item = find_item(&workshop, "scripts/tools/__pycache__");
    let found = workshop.scan_roots(&[workshop.path("scripts")]);
    assert!(found.items.is_empty(), "{:#?}", found.list_ids());
    workshop.start_repository("scripts", "");
    assert!(workshop.scan().items.is_empty());
    assert_refused(&workshop, &item, "nothing shows any more");
    std::fs::remove_dir_all(workshop.path("scripts/.git")).unwrap();
    workshop.ask_guard(&item).unwrap();
    let Target::Path { root, .. } = &mut item.target else {
        panic!("{item:?}");
    };
    *root = workshop.path("scripts");
    assert_refused(&workshop, &item, "nothing shows any more");
}

#[test]
fn a_cancelled_check_says_so_and_blames_nothing_else() {
    let workshop = Workshop::new();
    write_repository(&workshop);
    let item = find_item(&workshop, "app/.next");
    workshop.write("plain/Cargo.toml");
    workshop.write("plain/target/output");
    let plain = find_item(&workshop, "plain/target");
    let by_size = Filters {
        min_size: Some(1),
        ..Filters::default()
    };
    for (item, filters) in [
        (&item, Filters::default()),
        (&plain, Filters::default()),
        (&plain, by_size),
    ] {
        let guard = ProjectGuard {
            filters,
            ..workshop.guard()
        };
        guard.cancel.cancel();
        let reason = guard.still_ok(item).unwrap_err();
        assert_eq!(reason, "the run was stopped before this could be checked");
    }
}
