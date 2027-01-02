mod deepwash;
mod expected;
mod folder;
mod task;
mod throwaway;

use std::env;
use std::path::{Path, PathBuf};

use deepwash::{find_item, list, remove};
use deepwash_core::platform::{free_space, read_elevation};
use expected::{EXPECTED, Expected};
use folder::{list_entries, measure};
use serde_json::Value;
use task::is_about_a_task;
use throwaway::{Role, find_role};

const LAST_LINE: &str = "THE REAL TOOL WAS CHECKED TO THE END";
const LAST_LINE_OF_A_LIST: &str = "ONLY THE LIST WAS CHECKED, NO TOOL WAS STARTED";
const LAST_LINE_OF_A_REFUSAL: &str =
    "ONLY THE REFUSAL WAS CHECKED, THIS MACHINE GIVES NO RIGHTS OF THE ADMINISTRATOR";
const NEEDS_RIGHTS: &str = "it needs the rights of the administrator";
const TOLERATED_BYTES: u64 = 1_000_000;

#[test]
fn a_real_tool_empties_what_it_showed_and_nothing_before() {
    let role = find_role().unwrap_or_else(|reason| panic!("{reason}"));
    let Some(role) = role.filter(|role| !is_about_a_task(role)) else {
        return;
    };
    let elevation = read_elevation();
    println!("has the rights of the administrator: {elevation:?}");
    let expected = EXPECTED.iter().find(|expected| expected.rule == role.rule);
    let expected = expected.unwrap_or_else(|| panic!("'{}' is not in the list", role.rule));
    let watched = expected.locate_what_is_watched();
    let entries = (!role.only_previews).then(|| list_entries(&watched));
    let installed = role.installed_program.as_deref();
    let document = list(installed);
    if let Some(entries) = entries {
        let after = list_entries(&watched);
        assert_eq!(after, entries, "the preview changed something");
    }
    for planted in &role.must_stay {
        let path = planted.to_str().unwrap();
        let mut items = document["items"].as_array().unwrap().iter();
        assert!(items.all(|item| item["path"] != path), "{path} is offered");
    }
    let start = expected.write_start_of_id();
    if role.installed_program.is_some() {
        refuse_the_program_of_the_account(&start);
    }
    if let Some(item) = find_item(&document, "skipped", &start) {
        let reason = item["reason"].as_str().unwrap();
        let lacks_rights = cfg!(windows) && elevation.is_ok_and(|is_elevated| !is_elevated);
        assert!(lacks_rights && reason.contains(NEEDS_RIGHTS), "{reason}");
        check_command(expected, &item);
        println!("\n{LAST_LINE_OF_A_REFUSAL}");
        return;
    }
    let item = find_item(&document, "items", &start);
    let item = item.unwrap_or_else(|| panic!("no {start} in {document:#}"));
    assert_eq!(item["ticked"], false);
    check_command(expected, &item);
    if role.only_previews {
        println!("\n{LAST_LINE_OF_A_LIST}");
        return;
    }
    check_removal(&role, &item, &document);
    println!("\n{LAST_LINE}");
}

fn refuse_the_program_of_the_account(start: &str) {
    let document = list(None);
    assert!(find_item(&document, "items", start).is_none());
    let notes = document["notes"].to_string();
    assert!(
        notes.contains("is not started as the administrator"),
        "{notes}"
    );
}

fn check_command(expected: &Expected, item: &Value) {
    let revision = read_id(item).rsplit(':').next().unwrap();
    let words = item["command"].as_array().into_iter().flatten();
    let words: Vec<&str> = words.map(|word| word.as_str().unwrap()).collect();
    if expected.program.is_empty() {
        assert!(words.is_empty(), "{words:?}");
    } else {
        let program = words.iter().position(|word| expected.is_program(word));
        let program = program.unwrap_or_else(|| panic!("no {} in {words:?}", expected.program));
        assert_eq!(words[program + 1..], expected.list_arguments(revision));
    }
    assert_eq!(read_place(item), expected.locate(revision));
}

fn check_removal(role: &Role, item: &Value, preview: &Value) {
    let place = read_place(item);
    let is_a_file = place.is_file();
    for planted in role.must_go.iter().chain(&role.must_stay) {
        assert!(planted.exists(), "{planted:?} was not planted");
    }
    let (before, free_before) = (measure(&place), read_free_space());
    let installed = role.installed_program.as_deref();
    let document = remove(installed, read_id(item), preview);
    let (after, free_after) = (measure(&place), read_free_space());
    let result = find_item(&document, "items", read_id(item)).unwrap()["result"].clone();
    assert_eq!(result["outcome"], "removed", "{}", role.rule);
    for planted in &role.must_go {
        assert!(!planted.exists(), "{planted:?} is still there");
    }
    for planted in &role.must_stay {
        assert!(planted.exists(), "{planted:?} is gone");
    }
    assert!(!is_a_file || !place.exists(), "{place:?} is still there");
    let freed = result["bytes"].as_u64().unwrap();
    let really_freed = before.saturating_sub(after);
    println!(
        "{}: {before} bytes before, {after} after. Measured {really_freed}, told {freed} ({}), free space of the disk {free_before} before, {free_after} after, so {} more",
        role.rule,
        result["certainty"],
        i128::from(free_after) - i128::from(free_before)
    );
    assert!(really_freed > 0, "nothing was freed");
    if is_a_file && result["certainty"] == "at_least" {
        assert!(
            freed <= really_freed,
            "{freed} told, {really_freed} measured"
        );
        return;
    }
    assert!(
        freed.abs_diff(really_freed) <= TOLERATED_BYTES + really_freed / 20,
        "{freed} told, {really_freed} measured"
    );
}

fn read_free_space() -> u64 {
    free_space(&env::temp_dir()).unwrap()
}

fn read_id(item: &Value) -> &str {
    item["id"].as_str().unwrap()
}

fn read_place(item: &Value) -> PathBuf {
    Path::new(item["path"].as_str().unwrap()).to_path_buf()
}
