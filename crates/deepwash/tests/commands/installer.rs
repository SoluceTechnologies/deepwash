use std::fs;
use std::path::PathBuf;

use serde_json::Value;

use crate::support::{MadeUpHome, TAKES_NEW_INSTALLERS, create_file, is_there};

const TO_THE_TRASH: &str = "installer --apply --select";

pub fn add_installer(home: &MadeUpHome, name: &str) -> PathBuf {
    let path = home.locate(&["Downloads", name]);
    create_file(&path, 30, 1);
    let mut content = b"!<arch>\ndebian-binary   1700000000".to_vec();
    content.resize(20_000, 7);
    fs::write(&path, content).unwrap();
    path
}

fn run_with(home: &MadeUpHome, words: &str, more: &[&str]) -> crate::support::Ran {
    let words: Vec<&str> = words.split(' ').chain(more.iter().copied()).collect();
    home.run(&words)
}

#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "only a debug build lists new installers"
)]
fn installer_lists_and_selects_nothing_by_itself() {
    let home = MadeUpHome::new();
    let file = add_installer(&home, "editor.deb");
    create_file(&home.locate(&["Downloads", "letter.deb"]), 30, 100);
    create_file(&home.locate(&["Downloads", "photo.jpg"]), 30, 100);
    let ran = home.run(&["installer"]);
    assert_eq!(ran.code, 0, "{}", ran.messages);
    assert!(ran.results.contains("editor.deb (Debian package"));
    for other in ["letter.deb", "photo.jpg", "[x]  "] {
        assert!(!ran.results.contains(other), "{other}: {}", ran.results);
    }
    let end = "Nothing was removed, because no item is selected.";
    assert_eq!(ran.results.lines().last(), Some(end));
    let (_, document) = home.run_json(&["installer", "--permanent"]);
    let item = &document["items"][0];
    assert_eq!(document["command"], "installer");
    assert_eq!(item["tool"], "installer");
    assert_eq!(item["method"], "delete");
    assert_eq!(item["name"], "editor.deb");
    assert_eq!(item["ticked"], false);
    assert_eq!(item["risk"], "costly");
    assert!(item["last_changed"].as_i64().is_some());
    for field in ["rule", "family", "project", "command"] {
        assert_eq!(item[field], Value::Null, "{field}");
    }
    assert_eq!(home.run(&["installer", "--apply", "--yes"]).code, 0);
    assert!(is_there(&file));
}

#[cfg(target_os = "linux")]
#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "only a debug build lists new installers"
)]
fn installer_apply_moves_to_the_trash() {
    let home = MadeUpHome::new();
    let (file, other) = (add_installer(&home, "a.deb"), add_installer(&home, "b.deb"));
    let id = home.identify_with("installer", &file);
    let preview = run_with(&home, "installer --select", &[&id]);
    assert!(
        preview
            .results
            .contains("(Debian package, goes to the Trash)")
    );
    let end = "Nothing was moved. Use --apply to move what is selected to the Trash.";
    assert_eq!(preview.results.lines().last(), Some(end));
    let ran = run_with(&home, TO_THE_TRASH, &[&id]);
    assert_eq!(ran.code, 0, "{}", ran.messages);
    assert!(
        ran.results.contains("Moved to the Trash"),
        "{}",
        ran.results
    );
    let waiting = home.locate(&[".own", "data", "Trash", "files", "a.deb"]);
    assert!(is_there(&waiting) && !is_there(&file) && is_there(&other));
    let (_, history) = home.run_json(&["history"]);
    let item = &history["runs"][0]["items"][0];
    assert_eq!(item["outcome"], "trashed");
    assert_eq!(item["tool"], "installer");
}

#[cfg(any(windows, target_os = "macos"))]
#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "only a debug build lists new installers"
)]
fn without_a_trash_every_item_is_not_available_and_names_permanent() {
    let home = MadeUpHome::new();
    let file = add_installer(&home, "a.deb");
    let listed = home.run(&["installer"]);
    assert!(listed.results.contains("[-]"), "{}", listed.results);
    assert!(listed.results.contains("deepwash installer --permanent"));
    let id = home.identify_with("installer", &file);
    assert_eq!(run_with(&home, TO_THE_TRASH, &[&id]).code, 3);
    assert!(is_there(&file));
}

#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "only a debug build lists new installers"
)]
fn permanent_removes() {
    let home = MadeUpHome::new();
    let (file, other) = (add_installer(&home, "a.deb"), add_installer(&home, "b.deb"));
    let (_, document) = home.run_json(&["installer", "--permanent"]);
    let mut items = document["items"].as_array().unwrap().iter();
    let item = items.find(|item| item["name"] == "a.deb").unwrap();
    let id = item["id"].as_str().unwrap();
    let preview = run_with(&home, "installer --permanent --select", &[id]).results;
    for expected in [
        "a.deb (Debian package, removed for good)",
        "Use --apply to remove what is selected for good.",
    ] {
        assert!(preview.contains(expected), "{expected}: {preview}");
    }
    assert!(!preview.contains("Trash"), "{preview}");
    let ran = run_with(&home, "installer --permanent --apply --select", &[id]);
    assert_eq!(ran.code, 0, "{}", ran.messages);
    assert!(ran.results.contains("Removed 1 item"), "{}", ran.results);
    assert!(!is_there(&file) && is_there(&other));
    assert!(!is_there(&home.locate(&[".own", "data", "Trash"])));
}

#[test]
fn a_new_installer_is_not_listed_and_the_list_says_so() {
    let home = MadeUpHome::new();
    let file = add_installer(&home, "a.deb");
    let mut command = home.command();
    command.env_remove(TAKES_NEW_INSTALLERS);
    command.args(["installer", "--permanent", "--apply", "--yes"]);
    let output = command.output().unwrap();
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(!text.contains("a.deb"), "{text}");
    assert!(text.contains("came less than 14 days ago"), "{text}");
    assert!(is_there(&file));
}

#[test]
fn permanent_is_refused_with_another_command() {
    let home = MadeUpHome::new();
    let (cache, target) = (home.create_cache(), home.create_project("app"));
    for words in [
        "clean --permanent --apply --yes",
        "purge --permanent --apply --yes",
        "docker --permanent",
        "--permanent",
        "--permanent clean --apply --yes",
        "history --permanent",
    ] {
        assert_eq!(run_with(&home, words, &[]).code, 2, "{words}");
    }
    assert!(is_there(&cache) && is_there(&target));
}
