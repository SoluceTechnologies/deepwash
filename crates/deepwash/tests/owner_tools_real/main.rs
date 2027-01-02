mod deepwash;
mod expected;
mod folder;
mod throwaway;

use deepwash::{find_item, list, remove};
use expected::{EXPECTED, Expected};
use folder::{list_entries, measure};
use throwaway::{Role, find_role};

const LAST_LINE: &str = "THE REAL TOOL WAS CHECKED TO THE END";
const TOLERATED_BYTES: u64 = 1_000_000;

#[test]
fn a_real_tool_empties_what_it_showed_and_nothing_before() {
    let Some(role) = find_role() else {
        return;
    };
    let expected = EXPECTED.iter().find(|expected| expected.rule == role.rule);
    let expected = expected.unwrap_or_else(|| panic!("'{}' is not in the list", role.rule));
    let id = format!("owner:{}", expected.rule);
    let place = expected.locate();
    let entries = (!role.only_previews).then(|| list_entries(&place));
    let document = list();
    if let Some(entries) = entries {
        assert_eq!(
            list_entries(&place),
            entries,
            "the preview changed something"
        );
    }
    let item = find_item(&document, "items", &id);
    check_preview(expected, &item);
    if !role.only_previews {
        check_removal(&role, &id, &document);
    }
    println!("\n{LAST_LINE}");
}

fn check_preview(expected: &Expected, item: &serde_json::Value) {
    assert_eq!(item["ticked"], false);
    let words = item["command"].as_array().unwrap();
    let words: Vec<&str> = words.iter().map(|word| word.as_str().unwrap()).collect();
    let program = words.iter().position(|word| expected.is_program(word));
    let program = program.unwrap_or_else(|| panic!("no {} in {words:?}", expected.program));
    assert_eq!(words[program + 1..], expected.list_arguments());
    let shown = item["path"].as_str().unwrap();
    assert_eq!(std::path::Path::new(shown), expected.locate());
}

fn check_removal(role: &Role, id: &str, preview: &serde_json::Value) {
    let item = find_item(preview, "items", id);
    let place = std::path::PathBuf::from(item["path"].as_str().unwrap());
    let before = measure(&place);
    let document = remove(id, preview);
    let after = measure(&place);
    let result = &find_item(&document, "items", id)["result"];
    assert_eq!(result["outcome"], "removed", "{}", role.rule);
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
