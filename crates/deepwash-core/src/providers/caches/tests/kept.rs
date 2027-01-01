use std::fs;
use std::path::Path;

use super::fixtures::{Workshop, explain_skip, read_book, write_rule};
use super::removal::Removal;
use crate::model::Selection;
use crate::safety::System;
use crate::safety::tests::fixtures::link_to_folder;

const CURRENT_IN_STATE: &str = "paths.linux = ['~/.local/share/tool/versions/*']
versions = { current = { linux = '~/.local/state/tool/current' } }";

fn link(target: &Path, link: &Path) {
    fs::create_dir_all(link.parent().unwrap()).unwrap();
    link_to_folder(target, link);
}

fn plant(workshop: &Workshop, folder: &str, names: &[&str]) {
    for name in names {
        workshop.write(&format!("{folder}/{name}/entry"));
    }
}

#[test]
fn the_version_in_use_stays_wherever_a_variable_puts_its_link() {
    for folder in ["state", ".local/state", ".cache", "", "../disk"] {
        let book = read_book(&[write_rule("tool", CURRENT_IN_STATE)]);
        let mut removal = Removal::prepare(book, System::Linux);
        let workshop = &mut removal.workshop;
        let versions = workshop.path(".local/share/tool/versions");
        plant(workshop, ".local/share/tool/versions", &["1", "2", "3"]);
        let state = workshop.path(folder);
        link(&versions.join("1"), &state.join("tool/current"));
        workshop.set_variable("XDG_STATE_HOME", state);
        let applied = removal.remove(Selection::preselected);
        assert_eq!(applied.report.removed, 1, "{folder}");
        let left = ["1", "2", "3"].map(|version| versions.join(version).exists());
        assert_eq!(left, [true, false, true], "{folder}");
    }
}

#[test]
fn the_usual_link_counts_beside_the_one_of_a_variable() {
    let mut workshop = Workshop::new(&[("tool", CURRENT_IN_STATE)]);
    let versions = workshop.path(".local/share/tool/versions");
    plant(
        &workshop,
        ".local/share/tool/versions",
        &["1", "2", "3", "4"],
    );
    link(&versions.join("1"), &workshop.path("state/tool/current"));
    link(
        &versions.join("2"),
        &workshop.path(".local/state/tool/current"),
    );
    workshop.set_variable("XDG_STATE_HOME", workshop.path("state"));
    assert_eq!(workshop.list_found(), [".local/share/tool/versions/3"]);
}

#[test]
fn a_variable_without_a_full_path_hides_the_version_in_use() {
    let moved = "paths.linux = ['~/.tool/versions/*']
moved_by = { variable = 'XDG_STATE_HOME', replaces = { linux = '~/.tool' } }
versions = { current = { linux = '~/.tool/current' } }";
    for (rule, folder) in [
        (CURRENT_IN_STATE, ".local/share/tool/versions"),
        (moved, ".tool/versions"),
    ] {
        let mut workshop = Workshop::new(&[("tool", rule)]);
        plant(&workshop, folder, &["1", "2", "3"]);
        let item = workshop.find_only();
        workshop.set_variable("XDG_STATE_HOME", "state");
        let plan = workshop.scan();
        assert_eq!(plan.items.len(), 3);
        for item in &plan.items {
            let reason = explain_skip(item);
            assert!(
                reason.contains("XDG_STATE_HOME is no full path"),
                "{reason}"
            );
        }
        workshop.refuse(&item, "version in use");
        workshop.set_variable("XDG_STATE_HOME", "");
        workshop.ask_guard(&item).unwrap();
    }
}

#[test]
fn the_files_beside_a_kept_database_stay_with_it() {
    let rule = "paths.linux = ['~/.tool/*']\nkeep = ['state.db', 'old-wal']";
    let mut removal = Removal::prepare(read_book(&[write_rule("tool", rule)]), System::Linux);
    let kept = [
        "state.db",
        "state.db-wal",
        "STATE.DB-SHM",
        "state.db-journal",
        "old-wal",
    ];
    let kept = kept.map(|name| removal.workshop.write(&format!(".tool/{name}")));
    let others = ["state.db-old", "other-wal"];
    let others = others.map(|name| removal.workshop.write(&format!(".tool/{name}")));
    removal.remove(Selection::preselected);
    assert!(kept.iter().all(|file| file.exists()));
    assert!(others.iter().all(|file| !file.exists()));
}

#[test]
fn an_item_that_holds_what_a_rule_keeps_is_refused() {
    let whole = "paths.linux = ['~/.cache/tool']";
    let keeping = "paths.linux = ['~/.linked/*']\nkeep = ['settings']";
    let versions = "paths.linux = ['~/.linked/*']\nversions = {}";
    let in_use = "paths.linux = ['~/.other/*']
versions = { current = { linux = '~/.local/bin/tool' } }";
    for careful in [keeping, versions, in_use] {
        let mut workshop = Workshop::new(&[("whole", whole), ("careful", careful)]);
        plant(&workshop, ".cache/tool/deep", &["settings", "1", "2", "3"]);
        let item = workshop.find_only();
        assert!(item.preselected);
        workshop.ask_guard(&item).unwrap();
        let real = workshop.path(".cache/tool/deep");
        link(&real, &workshop.path(".linked"));
        link(&real.join("1"), &workshop.path(".local/bin/tool"));
        let plan = workshop.scan();
        let holder = workshop.find(&plan, ".cache/tool");
        let reason = explain_skip(&holder);
        assert!(reason.contains("holds"), "{reason}");
        assert!(!holder.preselected);
        workshop.refuse(&item, "holds");
        workshop.rules = read_book(&[write_rule("whole", whole)]);
        workshop.ask_guard(&item).unwrap();
    }
}

#[test]
fn a_name_of_keep_is_offered_by_the_rule_that_names_it_and_by_no_link() {
    let keeping = "paths.linux = ['~/.tool/*']\nkeep = ['cache']";
    let naming = "paths.linux = ['~/.tool/cache']";
    let linked = "paths.linux = ['~/.linked/cache']";
    for (other, expected) in [
        (naming, vec![".tool/cache", ".tool/pages"]),
        (linked, vec![".tool/pages"]),
    ] {
        for rules in [
            [("keeping", keeping), ("other", other)],
            [("other", other), ("keeping", keeping)],
        ] {
            let workshop = Workshop::new(&rules);
            plant(&workshop, ".tool", &["cache", "pages"]);
            link(&workshop.path(".tool"), &workshop.path(".linked"));
            let plan = workshop.scan();
            assert_eq!(workshop.list_places(&plan), expected);
            for item in &plan.items {
                assert!(item.preselected);
                workshop.ask_guard(item).unwrap();
            }
        }
    }
}

#[test]
fn a_name_of_keep_reached_through_a_variable_stays() {
    let mut workshop = Workshop::new(&[
        ("keeping", "paths.linux = ['~/.tool/*']\nkeep = ['cache']"),
        ("moved", "paths.linux = ['~/.cache/cache']"),
    ]);
    plant(&workshop, ".tool", &["cache"]);
    workshop.set_variable("XDG_CACHE_HOME", workshop.path(".tool"));
    assert!(workshop.list_found().is_empty());
}

#[test]
fn an_item_that_holds_versions_whose_link_cannot_be_read_is_refused() {
    let careful = "paths.linux = ['~/.linked/*']
versions = { current = { linux = '~/.local/bin/tool' } }";
    let whole = "paths.linux = ['~/.cache/tool']";
    let workshop = Workshop::new(&[("whole", whole), ("careful", careful)]);
    plant(&workshop, ".cache/tool/deep", &["1"]);
    link(
        &workshop.path(".cache/tool/deep"),
        &workshop.path(".linked"),
    );
    workshop.write(".local/bin/tool");
    let holder = workshop.find(&workshop.scan(), ".cache/tool");
    assert!(explain_skip(&holder).contains("holds"), "{holder:?}");
    workshop.refuse(&holder, "holds");
}

#[test]
fn a_version_that_stays_is_not_offered_by_the_rule_that_names_it_either() {
    let workshop = Workshop::new(&[
        ("versions", "paths.linux = ['~/.tool/*']\nversions = {}"),
        ("naming", "paths.linux = ['~/.tool/3']"),
    ]);
    plant(&workshop, ".tool", &["1", "2", "3"]);
    assert_eq!(workshop.list_found(), [".tool/1"]);
}

#[test]
fn a_name_of_keep_among_versions_is_offered_by_the_rule_that_names_it() {
    let keeping = "paths.linux = ['~/.tool/*']\nkeep = ['cache']\nversions = {}";
    let unreadable = "paths.linux = ['~/.tool/*']\nkeep = ['cache']
versions = { current = { linux = '~/.local/bin/tool' } }";
    let naming = "paths.linux = ['~/.tool/cache']";
    for (keeping, expected) in [
        (keeping, vec![".tool/1", ".tool/cache"]),
        (
            unreadable,
            vec![".tool/1", ".tool/2", ".tool/3", ".tool/cache"],
        ),
    ] {
        let alone = Workshop::new(&[("keeping", keeping)]);
        let both = Workshop::new(&[("keeping", keeping), ("naming", naming)]);
        for workshop in [&alone, &both] {
            plant(workshop, ".tool", &["1", "2", "3", "cache", "stable"]);
            workshop.write(".local/bin/tool");
        }
        assert_eq!(alone.list_found(), expected[..expected.len() - 1]);
        assert_eq!(both.list_found(), expected);
        let cache = both.find(&both.scan(), ".tool/cache");
        assert!(cache.preselected);
        both.ask_guard(&cache).unwrap();
    }
}
