use std::fs;

use serde_json::Value;

#[cfg(target_os = "linux")]
use crate::support::create_file;
use crate::support::{MadeUpHome, is_there};

pub fn find_entry<'document>(list: &'document Value, rule: &str) -> &'document Value {
    let mut entries = list.as_array().unwrap().iter();
    let found = entries.find(|entry| entry["rule"] == rule);
    found.unwrap_or_else(|| panic!("no {rule} in {list}"))
}

#[test]
fn clean_json_has_the_rule_of_each_item() {
    let home = MadeUpHome::new();
    home.create_cache();
    home.create_costly_cache();
    let (code, document) = home.run_json(&["clean"]);
    assert_eq!(code, 0, "{document}");
    assert_eq!(document["command"], "clean");
    assert_eq!(document["dry_run"], true);
    assert_eq!(document["incomplete"], false, "{document}");
    assert_eq!(document["totals"]["ticked"], 1);
    assert_eq!(document["totals"]["removal"], Value::Null);
    for (rule, name, risk) in [
        ("pnpm-cache", "pnpm cache", "safe"),
        ("cypress-browsers", "Cypress", "costly"),
    ] {
        let item = find_entry(&document["items"], rule);
        assert_eq!(item["tool"], "clean");
        assert_eq!(item["family"], "dev");
        assert_eq!(item["method"], "delete");
        assert_eq!(item["name"], name);
        assert_eq!(item["risk"], risk);
        assert_eq!(item["ticked"], risk == "safe");
        for key in ["command", "project", "last_used"] {
            assert_eq!(item.get(key), Some(&Value::Null), "{key} in {item}");
        }
        assert!(item["last_changed"].is_i64(), "{item}");
        assert!(item.get("kind").is_none() && item.get("engine").is_none());
    }
}

#[test]
fn the_added_fields_are_in_every_document() {
    let home = MadeUpHome::new();
    home.create_project("app");
    home.create_refused_project("refused");
    let (_, purge) = home.run_json(&["purge", "--apply"]);
    for entry in [&purge["items"][0], &purge["skipped"][0]] {
        assert_eq!(entry["method"], "delete");
        for key in ["rule", "family", "command"] {
            assert_eq!(entry.get(key), Some(&Value::Null), "{key} in {entry}");
        }
    }
    assert_eq!(purge["totals"]["removal"]["removed"], 1);
    assert_eq!(purge["totals"]["removal"]["trashed"], 0);
    let (_, history) = home.run_json(&["history"]);
    let record = &history["runs"][0]["items"][0];
    assert_eq!(record.get("rule"), Some(&Value::Null), "{record}");
    assert!(record["project"].as_str().unwrap().ends_with("app"));
}

#[cfg(target_os = "linux")]
#[test]
fn a_folder_that_deepwash_only_reports_has_a_size_and_an_advice_and_stays() {
    let home = MadeUpHome::new();
    let model = home.locate(&[".config", "google-chrome", "OptGuideOnDeviceModel", "one"]);
    create_file(&model, 30, 20_000);
    let (code, document) = home.run_json(&["clean"]);
    assert_eq!(code, 0, "{document}");
    assert_eq!(document["incomplete"], false);
    assert_eq!(document["totals"]["skipped"], 1);
    assert_eq!(document["totals"]["items"], 0);
    let entry = &document["skipped"][0];
    assert_eq!(entry["name"], "AI model of Chrome");
    assert_eq!(entry["rule"], Value::Null);
    assert!(
        entry["size"]["bytes"].as_u64().unwrap() >= 20_000,
        "{entry}"
    );
    assert!(entry["reason"].as_str().unwrap().contains("On-device AI"));
    let text = home.run(&["clean"]).results;
    assert!(text.contains("AI model of Chrome"), "{text}");
    assert!(text.contains("not available: Chrome downloaded"), "{text}");
    let path = entry["path"].as_str().unwrap();
    home.run(&["clean", "--select", path, "--apply", "--yes"]);
    assert!(is_there(&model));
}

#[test]
fn the_path_is_the_identifier_of_a_cache() {
    let home = MadeUpHome::new();
    let cache = home.create_cache();
    let costly = home.create_costly_cache();
    let (_, document) = home.run_json(&["clean"]);
    let item = find_entry(&document["items"], "pnpm-cache");
    assert_eq!(item["id"], item["path"]);
    let path = item["path"].as_str().unwrap();
    assert_eq!(
        fs::canonicalize(path).unwrap(),
        fs::canonicalize(&cache).unwrap()
    );
    let ran = home.run(&["clean", "--exclude", path, "--apply"]);
    assert_eq!(ran.code, 0, "{}", ran.messages);
    assert!(is_there(&cache) && is_there(&costly));
}

#[cfg(target_os = "linux")]
#[test]
fn a_strange_folder_variable_is_told_and_the_document_is_incomplete() {
    let home = MadeUpHome::new();
    let papers = home.locate(&["Documents"]);
    crate::support::create_file(&papers.join("pnpm").join("only copy"), 30, 10);
    let run = |arguments: &[&str]| {
        let mut command = home.command();
        let output = command
            .env("XDG_CACHE_HOME", &papers)
            .args(arguments)
            .output();
        let output = output.unwrap();
        assert_eq!(output.status.code(), Some(0), "{output:?}");
        String::from_utf8(output.stdout).unwrap()
    };
    let text = run(&["clean", "--apply"]);
    assert!(text.contains("Note: XDG_CACHE_HOME leads to"), "{text}");
    let document: Value = serde_json::from_str(&run(&["clean", "--json"])).unwrap();
    assert_eq!(document["incomplete"], true, "{document}");
    assert!(document["notes"].to_string().contains("XDG_CACHE_HOME"));
    assert!(is_there(&papers.join("pnpm").join("only copy")));
}

#[cfg(target_os = "macos")]
#[allow(
    clippy::disallowed_methods,
    reason = "the test takes a file out of its own made-up home"
)]
#[test]
fn a_folder_that_macos_hides_is_told_and_the_document_is_incomplete() {
    use crate::support::FILE_BEHIND_FULL_DISK_ACCESS;

    let home = MadeUpHome::new();
    home.create_cache();
    fs::remove_file(home.locate(&FILE_BEHIND_FULL_DISK_ACCESS)).unwrap();
    let (code, document) = home.run_json(&["clean"]);
    assert_eq!(code, 0);
    assert_eq!(document["incomplete"], true, "{document}");
    let skipped = find_entry(&document["skipped"], "slack-cache");
    assert!(
        skipped["reason"]
            .as_str()
            .unwrap()
            .contains("needs permission")
    );
    assert!(document["notes"].to_string().contains("Full Disk Access"));
    assert_eq!(document["totals"]["ticked"], 1);
}
