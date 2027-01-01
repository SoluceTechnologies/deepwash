use std::fs;
use std::path::Path;

use super::fixtures::{TOOL, Workshop, write_aged_file};
use crate::model::Target;
use crate::safety::tests::fixtures::link_to_folder;

fn link(target: &Path, link: &Path) {
    fs::create_dir_all(target).unwrap();
    fs::create_dir_all(link.parent().unwrap()).unwrap();
    link_to_folder(target, link);
}

#[test]
fn a_linked_cache_folder_is_cleaned_at_its_real_place() {
    let workshop = Workshop::new(&[("tool", TOOL)]);
    link(&workshop.outside("data/cache"), &workshop.path(".cache"));
    write_aged_file(&workshop.outside("data/cache/tool/entry"), 30);
    let item = workshop.find_only();
    assert_eq!(
        item.find_path().unwrap(),
        workshop.outside("data/cache/tool")
    );
    let Target::Path { root, .. } = &item.target else {
        panic!("{item:?}");
    };
    assert_eq!(*root, workshop.outside("data/cache"));
    workshop.ask_guard(&item).unwrap();
}

#[test]
fn a_home_behind_a_link_gives_real_paths() {
    let mut workshop = Workshop::new(&[("tool", TOOL), ("web", "paths.linux = ['~/.web/*/x']")]);
    workshop.write(".cache/tool/entry");
    workshop.write(".web/Default/x/entry");
    workshop.shown_home = workshop.outside("link-to-home");
    link(&workshop.home.clone(), &workshop.shown_home);
    let plan = workshop.scan();
    let expected = [".cache/tool", ".web/Default/x"];
    assert_eq!(workshop.list_places(&plan), expected);
    for item in &plan.items {
        workshop.ask_guard(item).unwrap();
    }
}

#[test]
fn the_folder_before_a_wildcard_may_be_a_link() {
    let workshop = Workshop::new(&[("web", "paths.linux = ['~/.web/*/x']")]);
    link(&workshop.outside("disk/web"), &workshop.path(".web"));
    write_aged_file(&workshop.outside("disk/web/Default/x/entry"), 30);
    assert_eq!(workshop.list_found(), ["outside/disk/web/Default/x"]);
}

#[test]
fn a_cache_folder_that_is_a_link_is_not_offered_and_named_once() {
    let workshop = Workshop::new(&[
        ("tool", TOOL),
        ("web", "paths.linux = ['~/.web/*/x']"),
        ("deeper", "paths.linux = ['~/.web/*/x/y']"),
    ]);
    let target = workshop.path("work");
    fs::create_dir_all(workshop.path("work/y")).unwrap();
    link(&target, &workshop.path(".cache/tool"));
    link(&target, &workshop.path(".web/Default/x"));
    let plan = workshop.scan();
    assert!(plan.items.is_empty(), "{:?}", workshop.list_places(&plan));
    assert_eq!(plan.notes.len(), 2, "{:?}", plan.notes);
    for note in &plan.notes {
        assert!(note.contains("is a link"), "{note}");
    }
    assert!(!plan.is_incomplete);
}

#[test]
fn nothing_is_offered_at_or_around_the_home_and_the_folders_of_deepwash() {
    let mut workshop = Workshop::new(&[
        (
            "home",
            "paths.linux = ['~/.tool/home']\nmoved_by = { variable = 'TOOL_HOME', replaces = { linux = '~/.tool' } }",
        ),
        ("own", "paths.linux = ['~/.cache/deepwash']"),
        ("below-own", "paths.linux = ['~/.local/state/deepwash/x']"),
        ("nested", "paths.linux = ['~/.nested/*']"),
    ]);
    workshop.write(".cache/deepwash/last_totals.json");
    workshop.write(".local/state/deepwash/x/journal");
    workshop.set_variable("TOOL_HOME", workshop.outside(""));
    link(&workshop.outside(""), &workshop.path(".nested"));
    let plan = workshop.scan();
    assert!(plan.items.is_empty(), "{:?}", workshop.list_places(&plan));
    assert_eq!(plan.notes.len(), 3, "{:?}", plan.notes);
    for note in &plan.notes {
        assert!(note.contains("your home folder or"), "{note}");
    }
}
