mod deepwash;
mod expected;
mod folder;
mod task;
mod throwaway;

use std::path::{Path, PathBuf};

use deepwash::{find_item, list, remove};
use expected::{EXPECTED, Expected};
use folder::{list_entries, measure};
use serde_json::Value;
use task::is_about_a_task;
use throwaway::{Role, find_role};

const LAST_LINE: &str = "THE REAL TOOL WAS CHECKED TO THE END";
const TOLERATED_BYTES: u64 = 1_000_000;

#[test]
fn a_real_tool_empties_what_it_showed_and_nothing_before() {
    let role = find_role().filter(|role| !is_about_a_task(role));
    let Some(role) = role else {
        return;
    };
    let expected = EXPECTED.iter().find(|expected| expected.rule == role.rule);
    let expected = expected.unwrap_or_else(|| panic!("'{}' is not in the list", role.rule));
    let watched = expected.locate_what_is_watched();
    let entries = (!role.only_previews).then(|| list_entries(&watched));
    let document = list();
    if let Some(entries) = entries {
        let after = list_entries(&watched);
        assert_eq!(after, entries, "the preview changed something");
    }
    let start = format!("owner:{}", expected.rule);
    let item = find_item(&document, "items", &start);
    check_preview(expected, &item);
    if !role.only_previews {
        check_removal(&role, &item, &document);
    }
    println!("\n{LAST_LINE}");
}

fn check_preview(expected: &Expected, item: &Value) {
    assert_eq!(item["ticked"], false);
    let revision = read_id(item).rsplit(':').next().unwrap();
    let words = item["command"].as_array().unwrap();
    let words: Vec<&str> = words.iter().map(|word| word.as_str().unwrap()).collect();
    let program = words.iter().position(|word| expected.is_program(word));
    let program = program.unwrap_or_else(|| panic!("no {} in {words:?}", expected.program));
    assert_eq!(words[program + 1..], expected.list_arguments(revision));
    assert_eq!(read_place(item), expected.locate(revision));
}

fn check_removal(role: &Role, item: &Value, preview: &Value) {
    let place = read_place(item);
    let is_a_file = place.is_file();
    for planted in role.must_go.iter().chain(&role.must_stay) {
        assert!(planted.exists(), "{planted:?} was not planted");
    }
    let before = measure(&place);
    let document = remove(read_id(item), preview);
    let after = measure(&place);
    let result = &find_item(&document, "items", read_id(item))["result"];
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
        "{}: {before} bytes before, {after} after, {freed} told",
        role.rule
    );
    assert!(really_freed > 0, "nothing was freed");
    assert!(
        freed.abs_diff(really_freed) <= TOLERATED_BYTES + really_freed / 20,
        "{freed} told, {really_freed} measured"
    );
}

fn read_id(item: &Value) -> &str {
    item["id"].as_str().unwrap()
}

fn read_place(item: &Value) -> PathBuf {
    Path::new(item["path"].as_str().unwrap()).to_path_buf()
}
