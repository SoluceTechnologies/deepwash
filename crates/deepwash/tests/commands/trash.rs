#[cfg(unix)]
use std::path::{Path, PathBuf};

#[cfg(unix)]
use serde_json::Value;

use crate::support::MadeUpHome;
#[cfg(unix)]
use crate::support::{create_file, is_there};

#[cfg(target_os = "linux")]
const WHY_IT_IS_NOT_SELECTED: &str = "not selected: files that you may want back are in it";

#[cfg(unix)]
fn throw_away(home: &MadeUpHome) -> PathBuf {
    let trash = if cfg!(target_os = "macos") {
        home.locate(&[".Trash"])
    } else {
        home.locate(&[".own", "data", "Trash"])
    };
    create_file(&trash.join("files").join("letter"), 30, 50_000);
    create_file(&trash.join("info").join("letter.trashinfo"), 30, 10);
    trash
}

#[cfg(unix)]
fn find_entry<'document>(document: &'document Value, list: &str, trash: &Path) -> &'document Value {
    let entries = document[list].as_array().unwrap().iter();
    let mut found = entries.filter(|entry| entry["rule"] == "trash");
    let entry = found.next().unwrap_or_else(|| panic!("{document:#}"));
    assert!(found.next().is_none());
    let path = entry["path"].as_str().unwrap();
    assert!(Path::new(path).ends_with(trash.file_name().unwrap()));
    entry
}

#[cfg(target_os = "linux")]
#[test]
fn clean_lists_the_trash_and_empties_it_only_when_it_is_named() {
    let home = MadeUpHome::new();
    let (trash, cache) = (throw_away(&home), home.create_cache());
    let beside = trash.with_file_name("beside");
    create_file(&beside, 30, 10);
    let listed = home.run(&["clean"]);
    assert_eq!(listed.code, 0, "{}", listed.messages);
    assert!(listed.results.contains("Trash (rule trash)\n    [ ]"));
    assert!(listed.results.contains(WHY_IT_IS_NOT_SELECTED));
    let (_, document) = home.run_json(&["clean"]);
    let entry = find_entry(&document, "items", &trash);
    for (field, expected) in [
        ("family", "trash"),
        ("risk", "data"),
        ("method", "delete"),
        ("name", "Trash"),
    ] {
        assert_eq!(entry[field], expected, "{entry:#}");
    }
    assert_eq!(
        (&entry["ticked"], &entry["command"]),
        (&false.into(), &Value::Null)
    );
    let id = entry["id"].as_str().unwrap().to_string();
    let ran = home.run(&["clean", "--apply", "--yes"]);
    assert_eq!(ran.code, 0, "{}", ran.messages);
    assert!(!is_there(&cache) && is_there(&trash.join("files").join("letter")));
    let ran = home.run(&["clean", "--select", &id, "--apply"]);
    assert_eq!(ran.code, 0, "{}", ran.messages);
    assert!(!is_there(&trash) && is_there(&beside));
    let history = home.run_json(&["history"]).1;
    let item = &history["runs"][0]["items"][0];
    assert_eq!(
        (&item["rule"], &item["outcome"]),
        (&"trash".into(), &"removed".into())
    );
}

#[cfg(target_os = "macos")]
#[test]
fn clean_lists_the_trash_and_opens_only_the_one_of_the_account() {
    let home = MadeUpHome::new();
    let trash = throw_away(&home);
    let (_, document) = home.run_json(&["clean"]);
    let entry = find_entry(&document, "skipped", &trash);
    assert_eq!(entry["method"], "empty", "{entry:#}");
    let id = entry["id"].as_str().unwrap().to_string();
    let ran = home.run(&["clean", "--select", &id, "--apply"]);
    assert_eq!(ran.code, 3, "{}", ran.messages);
    assert!(is_there(&trash.join("files").join("letter")));
}

#[test]
fn the_recycle_bin_of_this_computer_is_never_listed_in_the_sandbox() {
    let home = MadeUpHome::new();
    let (_, document) = home.run_json(&["clean"]);
    assert_eq!(document["items"].as_array().unwrap().len(), 0);
    let explained = home.run(&["rules", "explain", "recycle-bin"]);
    assert_eq!(explained.code, 0, "{}", explained.messages);
    let expected = "On Windows, no program is started. Deepwash asks Windows to empty:\n  \
        %SystemDrive%/$Recycle.Bin\n";
    assert!(
        explained.results.contains(expected),
        "{}",
        explained.results
    );
    assert!(!explained.results.contains(".exe"));
}
