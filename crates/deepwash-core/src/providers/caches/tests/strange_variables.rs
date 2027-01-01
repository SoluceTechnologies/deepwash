use super::fixtures::{Workshop, read_book, write_rule};
use super::removal::Removal;
use crate::model::{Selection, Weight};
use crate::platform::resolve_path;
use crate::safety::System;
use crate::safety::tests::fixtures::link_to_folder;

fn prepare() -> Removal {
    let rules = [
        ("pnpm", "paths.linux = ['~/.cache/pnpm']"),
        ("code", "paths.linux = ['~/.config/Code/Cache']"),
        (
            "tool",
            "paths.windows = ['%LOCALAPPDATA%/tool', '%APPDATA%/other']",
        ),
    ];
    let rules = rules.map(|(id, lines)| write_rule(id, lines));
    Removal::prepare(read_book(&rules), System::Linux)
}

fn assert_ignored(removal: &mut Removal, variable: &'static str, value: &str, own: &str) {
    let workshop = &mut removal.workshop;
    workshop.variables.clear();
    workshop.set_variable(variable, workshop.path(value));
    let file = workshop.write(&format!("{own}/only copy"));
    let applied = removal.remove(Selection::preselected);
    assert!(file.exists(), "{variable}={value}");
    assert_eq!(applied.report.removed, 0, "{variable}={value}");
    let plan = &removal.cleaner.plan;
    assert!(plan.items.is_empty(), "{variable}={value}: {plan:?}");
    assert_eq!(plan.notes.len(), 1, "{variable}={value}: {:?}", plan.notes);
    assert!(plan.notes[0].starts_with(variable), "{:?}", plan.notes);
    assert!(plan.is_incomplete);
}

#[test]
fn a_moved_folder_that_may_be_of_the_person_or_of_another_use_is_ignored_with_a_note() {
    for (variable, value, own) in [
        ("XDG_CACHE_HOME", "Documents", "Documents/pnpm"),
        ("XDG_CACHE_HOME", "Projects/.cache", "Projects/.cache/pnpm"),
        ("XDG_CACHE_HOME", ".config", ".config/pnpm"),
        ("XDG_CACHE_HOME", ".config/x", ".config/x/pnpm"),
        ("XDG_CACHE_HOME", ".local/share", ".local/share/pnpm"),
        ("XDG_CACHE_HOME", ".local/state", ".local/state/pnpm"),
        ("XDG_CONFIG_HOME", "", "Code/Cache"),
        ("XDG_CONFIG_HOME", "..", "../Code/Cache"),
        ("XDG_CONFIG_HOME", ".cache/x", ".cache/x/Code/Cache"),
    ] {
        assert_ignored(&mut prepare(), variable, value, own);
    }
    for (variable, value, own) in [
        ("LOCALAPPDATA", "Documents", "Documents/tool"),
        ("LOCALAPPDATA", "", "tool"),
        ("LOCALAPPDATA", "AppData/Roaming", "AppData/Roaming/tool"),
        ("APPDATA", "AppData/Local", "AppData/Local/other"),
        ("APPDATA", "AppData/Local/x", "AppData/Local/x/other"),
    ] {
        let mut removal = prepare();
        removal.workshop.system = System::Windows;
        assert_ignored(&mut removal, variable, value, own);
    }
}

#[test]
fn a_folder_that_two_variables_name_is_neither_of_both() {
    let mut removal = prepare();
    let workshop = &mut removal.workshop;
    let files = [".moved/pnpm/entry", ".moved/Code/Cache/entry"];
    let files = files.map(|file| workshop.write(file));
    workshop.set_variable("XDG_CACHE_HOME", workshop.path(".moved"));
    workshop.set_variable("XDG_CONFIG_HOME", workshop.path(".moved"));
    removal.remove(Selection::preselected);
    assert!(files.iter().all(|file| file.exists()));
    let notes = &removal.cleaner.plan.notes;
    assert_eq!(notes.len(), 2, "{notes:?}");
}

#[test]
fn a_moved_folder_below_a_hidden_one_counts() {
    let mut removal = prepare();
    let workshop = &mut removal.workshop;
    let files = [".own/caches/pnpm/entry", ".cache/pnpm/entry"];
    let files = files.map(|file| workshop.write(file));
    workshop.set_variable("XDG_CACHE_HOME", workshop.path(".own/caches"));
    let applied = removal.remove(Selection::preselected);
    assert_eq!(applied.report.removed, 2);
    assert!(files.iter().all(|file| !file.exists()));
    assert!(removal.cleaner.plan.notes.is_empty());
}

#[test]
fn a_moved_folder_outside_the_home_is_listed_and_never_ticked() {
    for (system, variable, place) in [
        (System::Linux, "XDG_CACHE_HOME", "pnpm"),
        (System::Windows, "LOCALAPPDATA", "tool"),
    ] {
        let mut workshop = Workshop::with_book(prepare().workshop.rules, system);
        let folder = workshop.outside("disk");
        super::fixtures::write_aged_file(&folder.join(place).join("entry"), 30);
        workshop.set_variable(variable, &folder);
        let mut item = workshop.find_only();
        assert!(!item.preselected);
        assert_eq!(item.reasons_not_ticked.len(), 1);
        assert!(item.reasons_not_ticked[0].text.contains(variable));
        assert_eq!(item.reasons_not_ticked[0].weight, Weight::Lasting);
        workshop.ask_guard(&item).unwrap();
        item.preselected = true;
        workshop.refuse(&item, variable);
    }
}

#[test]
fn a_variable_that_became_strange_stops_the_removal() {
    let mut workshop = prepare().workshop;
    workshop.home = workshop.outside("home");
    workshop.shown_home.clone_from(&workshop.home);
    workshop.write(".own/pnpm/entry");
    workshop.set_variable("XDG_CACHE_HOME", workshop.path(".own"));
    let item = workshop.find_only();
    workshop.set_variable("XDG_DATA_HOME", workshop.path(".own"));
    workshop.refuse(&item, "XDG_CACHE_HOME leads to");
}

#[test]
fn a_relative_value_is_told_and_an_empty_one_is_no_value() {
    let mut workshop = prepare().workshop;
    workshop.set_variable("XDG_CACHE_HOME", "cache");
    let notes = workshop.scan().notes;
    assert_eq!(notes.len(), 1, "{notes:?}");
    workshop.set_variable("XDG_CACHE_HOME", "");
    assert!(workshop.scan().notes.is_empty());
}

#[test]
fn a_variable_that_names_the_real_place_of_the_usual_folder_changes_nothing() {
    for real in ["Documents/caches", "../disk/caches"] {
        let mut workshop = prepare().workshop;
        workshop.home = workshop.outside("home");
        workshop.shown_home.clone_from(&workshop.home);
        workshop.write(&format!("{real}/pnpm/entry"));
        let real = resolve_path(&workshop.path(real)).unwrap();
        link_to_folder(&real, &workshop.path(".cache"));
        workshop.set_variable("XDG_CACHE_HOME", &real);
        let plan = workshop.scan();
        assert!(plan.notes.is_empty(), "{:?}", plan.notes);
        assert!(plan.items[0].preselected);
    }
}

#[test]
fn nothing_is_ticked_in_a_usual_folder_where_another_variable_leads() {
    for (variable, value, place) in [
        ("XDG_CONFIG_HOME", ".cache", ".cache/pnpm"),
        ("XDG_DATA_HOME", ".cache/pnpm/store", ".cache/pnpm"),
        ("XDG_CACHE_HOME", ".config", ".config/Code/Cache"),
    ] {
        let mut workshop = prepare().workshop;
        workshop.home = workshop.outside("home");
        workshop.shown_home.clone_from(&workshop.home);
        workshop.write(&format!("{place}/entry"));
        let mut item = workshop.find_only();
        assert!(item.preselected);
        workshop.set_variable(variable, workshop.path(value));
        workshop.refuse(&item, variable);
        item = workshop.find_only();
        assert!(!item.preselected);
        assert_eq!(item.reasons_not_ticked.len(), 1);
        assert!(item.reasons_not_ticked[0].text.contains(variable));
        assert_eq!(item.reasons_not_ticked[0].weight, Weight::Lasting);
        workshop.ask_guard(&item).unwrap();
    }
}

#[test]
fn nothing_is_ticked_in_a_moved_folder_where_another_variable_leads() {
    for (cache, config, place) in [
        (".own", ".own/pnpm", ".own/pnpm"),
        (".own", ".own/other", ".own/pnpm"),
        (".own/caches", ".own/caches/x", ".own/caches/pnpm"),
        (".local", ".settings", ".local/pnpm"),
    ] {
        let mut removal = prepare();
        let file = removal.workshop.write(&format!("{place}/settings"));
        let workshop = &mut removal.workshop;
        workshop.set_variable("XDG_CACHE_HOME", workshop.path(cache));
        workshop.set_variable("XDG_CONFIG_HOME", workshop.path(config));
        removal.remove(Selection::preselected);
        assert!(file.exists(), "{cache} {config}");
        let plan = &removal.cleaner.plan;
        let item = removal.workshop.find(plan, place);
        assert!(!item.preselected, "{cache} {config}");
        let reason = &item.reasons_not_ticked[0];
        assert!(reason.text.contains("leads into the folder around it"));
        assert_eq!(reason.weight, Weight::Lasting);
    }
}

#[test]
fn an_ignored_variable_that_leads_around_everything_unticks_nothing() {
    let mut workshop = prepare().workshop;
    workshop.write(".cache/pnpm/entry");
    workshop.set_variable("XDG_CONFIG_HOME", workshop.home.clone());
    assert!(workshop.find_only().preselected);
}
