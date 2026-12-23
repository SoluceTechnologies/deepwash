use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use rustix::process::geteuid;

use super::fixtures::{Project, exists};
use crate::exec::removal::{RemovalError, remove_path};
use crate::model::Method;

const NO_WRITING: u32 = 0o555;
const USUAL: u32 = 0o755;

fn set_mode(path: &Path, mode: u32) {
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
}

fn read_mode(path: &Path) -> u32 {
    fs::metadata(path).unwrap().permissions().mode() & 0o777
}

fn permissions_do_not_apply_to_me() -> bool {
    geteuid().is_root()
}

#[test]
fn folders_without_write_permission_inside_the_item_go_too() {
    let project = Project::new();
    for folder in ["debug/deps", "debug", "empty", ""] {
        set_mode(&project.target.join(folder), NO_WRITING);
    }
    project.remove_target().unwrap();
    assert!(!exists(&project.target));
    project.assert_neighbours_are_intact();
}

#[test]
fn an_empty_folder_that_can_only_be_listed_goes_too() {
    let project = Project::new();
    set_mode(&project.target.join("empty"), 0o444);
    project.remove_target().unwrap();
    assert!(!exists(&project.target));
}

#[test]
fn a_parent_without_write_permission_keeps_the_whole_item_and_its_own_mode() {
    if permissions_do_not_apply_to_me() {
        return;
    }
    let project = Project::new();
    let parent = project.home.path("projects/app");
    let cleared = project.clear_target();
    set_mode(&parent, NO_WRITING);
    let outcome = remove_path(cleared);
    let mode = read_mode(&parent);
    set_mode(&parent, USUAL);
    assert!(
        matches!(outcome, Err(RemovalError::NotRemoved { .. })),
        "{outcome:?}"
    );
    assert_eq!(mode, NO_WRITING);
    assert!(exists(&project.target.join("debug/deps/app.o")));
    assert!(exists(&project.target.join("release/app")));
}

#[test]
fn emptying_a_folder_without_write_permission_changes_nothing() {
    if permissions_do_not_apply_to_me() {
        return;
    }
    let project = Project::new();
    let cleared = project.clear(&project.target, Method::EmptyContents);
    set_mode(&project.target, NO_WRITING);
    let outcome = remove_path(cleared);
    assert!(
        matches!(outcome, Err(RemovalError::NotRemoved { .. })),
        "{outcome:?}"
    );
    assert_eq!(read_mode(&project.target), NO_WRITING);
    assert!(exists(&project.target.join("debug/deps/app.o")));
    set_mode(&project.target, USUAL);
}

#[test]
fn an_item_left_whole_names_what_blocked_it() {
    if permissions_do_not_apply_to_me() {
        return;
    }
    let project = Project::new();
    let item = project.home.path("projects/app/build");
    let locked = project.home.create_folder("projects/app/build/deep/locked");
    let cleared = project.clear(&item, Method::Delete);
    set_mode(&locked, 0o000);
    let error = remove_path(cleared).unwrap_err();
    set_mode(&locked, USUAL);
    let message = error.to_string();
    assert!(
        matches!(&error, RemovalError::NotRemoved { place, .. } if *place == locked),
        "{message}"
    );
    assert!(message.contains("build' was left whole"), "{message}");
    assert!(
        message.contains("deep/locked' cannot be removed"),
        "{message}"
    );
}

#[test]
fn an_item_removed_in_part_says_so_and_names_what_blocked_it() {
    if permissions_do_not_apply_to_me() {
        return;
    }
    let project = Project::new();
    let locked = project.target.join("debug/deps");
    set_mode(&locked, 0o000);
    let error = project.remove_target().unwrap_err();
    set_mode(&locked, USUAL);
    let message = error.to_string();
    assert!(
        matches!(&error, RemovalError::PartlyRemoved { place, .. } if *place == locked),
        "{message}"
    );
    assert!(message.contains("part of"), "{message}");
    assert!(message.contains("debug/deps"), "{message}");
    assert!(exists(&locked.join("app.o")));
    project.assert_neighbours_are_intact();
}
