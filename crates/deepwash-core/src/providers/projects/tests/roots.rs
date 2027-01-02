use std::fs;
use std::path::PathBuf;

use super::fixtures::{Workshop, write_aged_file};
use crate::platform::Dirs;
use crate::providers::projects::find_default_roots;
use crate::safety::tests::fixtures::create_mount_table;
use crate::safety::tests::fixtures::link_to_folder;
use crate::scan::Walker;

fn write_project(workshop: &Workshop) {
    workshop.write("group/app/Cargo.toml");
    workshop.write("group/app/target/output");
}

#[test]
fn nested_repeated_and_linked_roots_give_each_item_once() {
    let workshop = Workshop::new();
    write_project(&workshop);
    let link = workshop.home.join("link");
    link_to_folder(&workshop.path("group"), &link);
    let found = workshop.scan_roots(&[
        workshop.path(""),
        workshop.path("group"),
        workshop.path("group"),
        workshop.path("group/app"),
        workshop.path("group").join("../group/app/"),
        link.join("app"),
        link,
    ]);
    assert_eq!(found.items.len(), 1, "{:#?}", found.list_ids());
    assert!(found.is_ticked(&workshop, "group/app/target"));
}

#[test]
fn a_root_in_another_letter_case_gives_each_item_once() {
    let workshop = Workshop::new();
    write_project(&workshop);
    let found = workshop.scan_roots(&[workshop.path("group"), workshop.path("GROUP")]);
    assert_eq!(found.items.len(), 1, "{:#?}", found.list_ids());
    let ignores_case = workshop.path("GROUP").exists();
    assert_eq!(found.notes.is_empty(), ignores_case, "{:?}", found.notes);
}

#[test]
fn a_root_that_is_not_a_folder_is_noted() {
    let workshop = Workshop::new();
    let file = workshop.write("file");
    let found = workshop.scan_roots(&[file, workshop.path("missing")]);
    assert_eq!(found.notes.len(), 2, "{:?}", found.notes);
    assert!(found.notes.iter().all(|note| note.contains("not a folder")));
}

#[test]
fn default_roots_are_the_usual_folders_and_those_that_hold_a_project() {
    let workshop = Workshop::new();
    let home = &workshop.home;
    for folder in ["dev", "Projects", "Pictures/holidays", "RustroverProjects"] {
        fs::create_dir_all(home.join(folder)).unwrap();
    }
    for file in [
        "clients/shop/package.json",
        "single/Cargo.toml",
        "too-deep/one/two/package.json",
        "Library/tool/package.json",
        ".hidden/tool/package.json",
        "tools/node_modules/package.json",
        "src",
    ] {
        write_aged_file(&home.join(file), "", 1);
    }
    link_to_folder(&home.join("Pictures"), &home.join("www"));
    link_to_folder(&home.join("single"), &home.join("linked"));
    let dirs = Dirs {
        home: home.clone(),
        config: PathBuf::new(),
        state: PathBuf::new(),
        cache: PathBuf::new(),
    };
    let expected = [
        "Projects",
        "RustroverProjects",
        "clients",
        "dev",
        "single",
        "www",
    ];
    let walker = Walker::new(Some(1), create_mount_table(&[])).unwrap();
    let roots = find_default_roots(&dirs, &walker);
    assert!(roots.mounts_left_out.is_empty());
    assert_eq!(roots.folders, expected.map(|name| home.join(name)));
}

#[test]
fn a_missing_home_has_no_default_roots() {
    let missing = PathBuf::from(if cfg!(windows) { r"C:\none" } else { "/none" });
    let dirs = Dirs {
        home: missing.clone(),
        config: missing.clone(),
        state: missing.clone(),
        cache: missing,
    };
    let walker = Walker::new(Some(1), create_mount_table(&[])).unwrap();
    let roots = find_default_roots(&dirs, &walker);
    assert!(roots.folders.is_empty());
}

#[test]
fn a_root_inside_another_keeps_the_project_around_it() {
    let workshop = Workshop::new();
    workshop.write("py/pyproject.toml");
    workshop.write("py/src/package/__pycache__/module.pyc");
    let found = workshop.scan_roots(&[workshop.path("py/src"), workshop.path("py")]);
    assert_eq!(found.items.len(), 1, "the item is lost");
    let item = found.get(&workshop, "py/src/package/__pycache__");
    assert!(item.preselected);
    workshop.ask_guard(item).unwrap();
}

#[test]
fn a_root_that_the_outer_one_never_reaches_is_still_scanned() {
    let workshop = Workshop::new();
    for place in [".hidden/app", "outer/node_modules/app", "outer/target/app"] {
        workshop.write(&format!("{place}/Cargo.toml"));
        workshop.write(&format!("{place}/target/output"));
    }
    workshop.write("outer/Cargo.toml");
    let found = workshop.scan_roots(&[
        workshop.path(""),
        workshop.path(".hidden/app"),
        workshop.path("outer/node_modules/app"),
        workshop.path("outer/node_modules"),
    ]);
    let mut places = found.list_ids();
    places.sort_unstable();
    assert_eq!(places.len(), 3, "{places:#?}");
    assert!(found.is_offered(&workshop, ".hidden/app/target"));
    assert!(found.is_offered(&workshop, "outer/node_modules/app/target"));
    assert!(found.is_offered(&workshop, "outer/target"));
}
