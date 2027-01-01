use std::fs;

use super::fixtures::{TOOL, Workshop, write_aged_file};
use crate::safety::System;
use crate::safety::tests::fixtures::link_to_folder;

const UV: &str = "paths.linux = ['~/.cache/uv']
moved_by = { variable = 'UV_CACHE_DIR', replaces = { linux = '~/.cache/uv' } }
proof = ['CACHEDIR.TAG', 'wheels']";
const NPM: &str = "paths.linux = ['~/.npm/_cacache']
moved_by = { variable = 'npm_config_cache', replaces = { linux = '~/.npm' } }";

#[test]
fn the_same_folder_reached_twice_is_listed_once() {
    let mut workshop = Workshop::new(&[
        ("tool", TOOL),
        ("linked", "paths.linux = ['~/.linked/tool']"),
    ]);
    workshop.write(".cache/tool/entry");
    link_to_folder(&workshop.path(".cache"), &workshop.path(".linked"));
    workshop.set_variable("XDG_CACHE_HOME", workshop.path(".cache"));
    assert_eq!(workshop.list_found(), [".cache/tool"]);
}

#[test]
fn the_usual_place_and_the_moved_one_are_both_looked_at() {
    for (variable, usual) in [
        ("XDG_CACHE_HOME", ".cache"),
        ("XDG_CONFIG_HOME", ".config"),
        ("XDG_DATA_HOME", ".local/share"),
        ("XDG_STATE_HOME", ".local/state"),
    ] {
        let rule = format!("paths.linux = ['~/{usual}/tool/*/x']");
        let mut workshop = Workshop::new(&[("tool", &rule)]);
        workshop.write(&format!("{usual}/tool/1/x/entry"));
        write_aged_file(&workshop.outside("moved/tool/2/x/entry"), 30);
        workshop.set_variable(variable, workshop.outside("moved"));
        let expected = [&format!("{usual}/tool/1/x"), "outside/moved/tool/2/x"];
        let plan = workshop.scan();
        assert_eq!(workshop.list_places(&plan), expected, "{variable}");
        for item in &plan.items {
            workshop.ask_guard(item).unwrap();
        }
        workshop.system = System::MacOs;
        assert!(workshop.list_found().is_empty());
    }
}

#[test]
fn the_folders_of_windows_are_read_from_their_variables_and_at_their_usual_place() {
    let rule = "paths.windows = ['%LOCALAPPDATA%/tool', '%APPDATA%/tool']";
    let mut workshop = Workshop::new(&[("tool", rule)]);
    workshop.system = System::Windows;
    workshop.write("AppData/Local/tool/entry");
    workshop.write("AppData/Roaming/tool/entry");
    write_aged_file(&workshop.outside("local/tool/entry"), 30);
    write_aged_file(&workshop.outside("roaming/tool/entry"), 30);
    let usual = ["AppData/Local/tool", "AppData/Roaming/tool"];
    assert_eq!(workshop.list_found(), usual);
    workshop.set_variable("LOCALAPPDATA", workshop.outside("local"));
    workshop.set_variable("APPDATA", workshop.outside("roaming"));
    let moved = ["outside/local/tool", "outside/roaming/tool"];
    assert_eq!(workshop.list_found(), [usual, moved].concat());
}

#[test]
fn a_moved_cache_without_its_proof_is_not_offered() {
    let mut workshop = Workshop::new(&[("uv", UV)]);
    workshop.write("Projects/work/letter");
    workshop.set_variable("UV_CACHE_DIR", workshop.path("Projects"));
    let refused = |workshop: &Workshop| {
        let plan = workshop.scan();
        assert!(plan.items.is_empty(), "{plan:?}");
        assert_eq!(plan.notes.len(), 1, "{:?}", plan.notes);
        assert!(plan.notes[0].contains("UV_CACHE_DIR"), "{:?}", plan.notes);
    };
    refused(&workshop);
    workshop.write("Projects/CACHEDIR.TAG");
    refused(&workshop);
    link_to_folder(
        &workshop.path("Projects/work"),
        &workshop.path("Projects/wheels"),
    );
    refused(&workshop);
    fs::remove_dir_all(workshop.path("Projects")).unwrap();
    workshop.write("Projects/CACHEDIR.TAG");
    workshop.write("Projects/wheels/entry");
    let item = workshop.find_only();
    assert_eq!(item.find_path().unwrap(), workshop.path("Projects"));
    workshop.ask_guard(&item).unwrap();
}

#[test]
fn a_moved_folder_whose_contents_go_needs_its_proof_too() {
    let rule = UV.replace("['~/.cache/uv']", "['~/.cache/uv/*']");
    let mut workshop = Workshop::new(&[("uv", &rule)]);
    workshop.write("Projects/work/letter");
    workshop.set_variable("UV_CACHE_DIR", workshop.path("Projects"));
    let plan = workshop.scan();
    assert!(plan.items.is_empty(), "{plan:?}");
    assert_eq!(plan.notes.len(), 1, "{:?}", plan.notes);
}

#[test]
fn a_variable_that_names_the_usual_place_needs_no_proof() {
    let mut workshop = Workshop::new(&[("uv", UV)]);
    workshop.write(".cache/uv/entry");
    workshop.set_variable("UV_CACHE_DIR", workshop.path(".cache/uv"));
    let plan = workshop.scan();
    assert_eq!(workshop.list_places(&plan), [".cache/uv"]);
    assert!(plan.notes.is_empty(), "{:?}", plan.notes);
}

#[test]
fn a_name_after_the_moved_folder_needs_no_proof() {
    let mut workshop = Workshop::new(&[("npm", NPM)]);
    workshop.write("Projects/work/letter");
    workshop.write("Projects/_cacache/entry");
    workshop.set_variable("npm_config_cache", workshop.path("Projects"));
    assert_eq!(workshop.list_found(), ["Projects/_cacache"]);
}

#[test]
fn a_relative_folder_is_ignored_even_when_it_exists() {
    let rule = "paths.linux = ['~/.tool/providers']
moved_by = { variable = 'TOOL_HOME', replaces = { linux = '~/.tool' } }";
    let mut workshop = Workshop::new(&[("tool", rule)]);
    workshop.set_variable("TOOL_HOME", "src");
    assert!(fs::exists("src/providers").unwrap());
    assert!(workshop.scan().items.is_empty());
}

#[test]
fn a_variable_that_is_empty_relative_or_leads_nowhere_is_ignored_without_a_note() {
    let mut workshop = Workshop::new(&[("uv", UV), ("npm", NPM), ("tool", TOOL)]);
    workshop.write(".cache/uv/entry");
    workshop.write(".npm/_cacache/entry");
    workshop.write(".cache/tool/entry");
    let missing = workshop.outside("missing").into_os_string();
    for value in [
        "".into(),
        "0".into(),
        ".cache/uv".into(),
        "~/x".into(),
        "/".into(),
        missing,
    ] {
        for variable in ["UV_CACHE_DIR", "npm_config_cache", "XDG_CACHE_HOME"] {
            workshop.set_variable(variable, value.clone());
        }
        let plan = workshop.scan();
        let expected = [".cache/tool", ".cache/uv", ".npm/_cacache"];
        assert_eq!(workshop.list_places(&plan), expected, "{value:?}");
        assert!(plan.notes.is_empty(), "{value:?}: {:?}", plan.notes);
    }
}
