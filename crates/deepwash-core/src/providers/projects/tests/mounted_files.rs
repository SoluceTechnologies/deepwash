use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use super::active_projects::{assert_only_active, change, create_rust_project};
use super::fixtures::{Found, Workshop, collect};
use super::programs::WaitingProgram;
use crate::model::Item;
use crate::platform::Mounts;
use crate::platform::questions::WatchedPlace;
use crate::providers::projects::{ProjectGuard, Projects};
use crate::safety::Guard;
use crate::safety::tests::fixtures::{create_mount_table, create_mount_table_with_servers};
use crate::scan::Walker;

fn scan_with(workshop: &Workshop, mounts: &Arc<Mounts>) -> Found {
    collect(&Projects {
        walker: start_walker(mounts),
        ..workshop.projects(&[workshop.path("")], &[])
    })
}

fn open_guard(workshop: &Workshop, mounts: &Arc<Mounts>) -> ProjectGuard {
    ProjectGuard {
        walker: start_walker(mounts),
        ..workshop.guard()
    }
}

fn start_walker(mounts: &Arc<Mounts>) -> Arc<Walker> {
    Arc::new(Walker::new(Some(4), Arc::clone(mounts)).unwrap())
}

fn list_places(workshop: &Workshop, places: &[&str]) -> Vec<PathBuf> {
    places.iter().map(|place| workshop.path(place)).collect()
}

const INNER_OUTPUT: &str = "mono/packages/web/.next";

fn write_package_inside_another(workshop: &Workshop) {
    workshop.write("mono/tools/script.js");
    workshop.write("mono/packages/web/package.json");
    workshop.write("mono/packages/web/.next/page.html");
}

#[test]
fn a_program_beside_a_mounted_project_file_keeps_the_packages_below() {
    let workshop = Workshop::new();
    write_package_inside_another(&workshop);
    workshop.write("mono/package.json");
    let mounts = create_mount_table(&list_places(&workshop, &["mono/package.json"]));
    let quiet = scan_with(&workshop, &mounts);
    let item = quiet.get(&workshop, INNER_OUTPUT);
    assert!(item.preselected);
    let guard = open_guard(&workshop, &mounts);
    guard.still_ok(item).unwrap();

    let _program = WaitingProgram::start_in(&workshop.path("mono/tools"));
    let found = scan_with(&workshop, &mounts);
    assert!(!found.is_ticked(&workshop, INNER_OUTPUT));
    let reason = guard.still_ok(item).unwrap_err();
    assert!(reason.contains("runs in this project"), "{reason}");
}

#[test]
fn the_date_of_a_mounted_source_file_counts() {
    let workshop = Workshop::new();
    create_rust_project(&workshop, "app");
    let source = "app/src/deep/inside/main.rs";
    change(&workshop, source);
    let mounts = create_mount_table(&list_places(&workshop, &[source]));
    assert_only_active(&workshop, &scan_with(&workshop, &mounts), "app/target");
}

#[test]
fn a_mounted_project_file_makes_one_project_of_what_is_below() {
    let workshop = Workshop::new();
    create_rust_project(&workshop, "shop/backend");
    workshop.write("shop/package.json");
    change(&workshop, "shop/frontend/index.js");
    let mounts = create_mount_table(&list_places(&workshop, &["shop/package.json"]));
    let found = scan_with(&workshop, &mounts);
    assert_only_active(&workshop, &found, "shop/backend/target");
}

#[test]
fn a_mounted_file_is_not_named_as_a_folder_that_was_not_searched() {
    let workshop = Workshop::new();
    create_rust_project(&workshop, "app");
    workshop.write("app/secrets");
    let mounts = create_mount_table(&list_places(&workshop, &["app/secrets"]));
    let found = scan_with(&workshop, &mounts);
    assert!(found.notes.is_empty(), "{:?}", found.notes);
    assert!(!found.is_incomplete);
}

fn find_item_without_mounts(workshop: &Workshop) -> Item {
    let item = workshop.scan().get(workshop, INNER_OUTPUT).clone();
    workshop.ask_guard(&item).unwrap();
    item
}

fn assert_kept(workshop: &Workshop, mounts: &Arc<Mounts>, item: &Item, name: &str) {
    let found = scan_with(workshop, mounts);
    let shown = found.explain_skip(workshop, INNER_OUTPUT);
    let refused = open_guard(workshop, mounts).still_ok(item).unwrap_err();
    for reason in [shown, &refused] {
        assert!(reason.contains(name), "{reason}");
        assert!(reason.contains("could not be read"), "{reason}");
    }
}

#[test]
fn a_project_file_on_a_server_is_never_asked_and_keeps_what_is_below() {
    for name in ["package.json", "uv.lock", "App.csproj"] {
        let workshop = Workshop::new();
        write_package_inside_another(&workshop);
        let item = find_item_without_mounts(&workshop);
        let server = workshop.write(&format!("mono/{name}"));
        let watched = WatchedPlace::start(&server);
        let mounts = create_mount_table_with_servers(&[server]);
        assert_kept(&workshop, &mounts, &item, name);
        watched.assert_never_asked();
    }
}

#[test]
fn a_mounted_folder_named_like_a_project_file_is_no_project() {
    let workshop = Workshop::new();
    write_package_inside_another(&workshop);
    workshop.write("mono/target/output");
    let item = find_item_without_mounts(&workshop);
    fs::create_dir(workshop.path("mono/Cargo.toml")).unwrap();
    let mounts = create_mount_table(&list_places(&workshop, &["mono/Cargo.toml"]));
    assert!(!scan_with(&workshop, &mounts).is_offered(&workshop, "mono/target"));
    assert_kept(&workshop, &mounts, &item, "Cargo.toml");
}

#[test]
fn a_project_file_that_was_not_read_unticks_the_rest_of_its_repository() {
    let workshop = Workshop::new();
    create_rust_project(&workshop, "repository/one");
    create_rust_project(&workshop, "repository/two");
    workshop.start_repository("repository", "target\n");
    let server = workshop.write("repository/two/package.json");
    let mounts = create_mount_table_with_servers(&[server]);
    let found = scan_with(&workshop, &mounts);
    let reasons = found.list_reasons(&workshop, "repository/one/target");
    assert!(reasons[0].contains("a part of its project"), "{reasons:?}");
    assert!(!found.is_ticked(&workshop, "repository/one/target"));
}
