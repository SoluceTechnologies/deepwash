use deepwash_core::rules::RuleBook;
use deepwash_core::safety::System;
use serde_json::Value;

use crate::support::{MadeUpHome, is_there};

fn list_ids(document: &Value) -> Vec<&str> {
    let rules = document["rules"].as_array().unwrap().iter();
    rules.map(|rule| rule["id"].as_str().unwrap()).collect()
}

#[test]
fn rules_list_names_every_rule_of_this_system() {
    let home = MadeUpHome::new();
    let book = RuleBook::load().unwrap();
    let alone = home.run(&["rules"]);
    let list = home.run(&["rules", "list"]);
    assert_eq!((alone.code, list.code), (0, 0));
    assert_eq!(alone.results, list.results);
    let (code, document) = home.run_json(&["rules"]);
    assert_eq!(code, 0);
    assert_eq!(document["command"], "rules");
    assert!(document.get("dry_run").is_none(), "{document}");
    let ids = list_ids(&document);
    for rule in book.iterate() {
        let is_of_this_system = book
            .iterate_for(System::CURRENT)
            .any(|own| own.id == rule.id);
        assert_eq!(ids.contains(&rule.id.as_str()), is_of_this_system);
        assert_eq!(list.results.contains(&rule.name), is_of_this_system);
    }
    let others = book.iterate_for(System::MacOs).count();
    let expected = format!("{others} for macOS");
    let counts = if cfg!(target_os = "macos") {
        format!("{others} rules for macOS")
    } else {
        expected
    };
    assert!(list.results.contains(&counts), "{}", list.results);
    assert!(document["notes"][0].as_str().unwrap().contains(&counts));
}

#[test]
fn rules_look_at_no_folder_of_the_home() {
    let home = MadeUpHome::new();
    home.write_config("keep = [");
    let nowhere = home.locate(&["missing"]);
    for arguments in [&["rules"][..], &["rules", "explain", "npm-cache"]] {
        let mut command = home.command();
        command.env("HOME", &nowhere).env("USERPROFILE", &nowhere);
        let output = command.args(arguments).output().unwrap();
        assert_eq!(output.status.code(), Some(0), "{output:?}");
        assert!(output.stderr.is_empty(), "{output:?}");
    }
    assert!(!is_there(&nowhere) && !is_there(&home.locate_dirs().state));
}

#[test]
fn rules_explain_prints_source_paths_and_reason() {
    let home = MadeUpHome::new();
    let ran = home.run(&["rules", "explain", "playwright-browsers"]);
    assert_eq!(ran.code, 0, "{}", ran.messages);
    for expected in [
        "playwright-browsers  Playwright browsers\n",
        "Family: Developer tools\n",
        "Not selected by default: these browsers run the tests of your projects",
        "Looks on Linux at:\n  ~/.cache/ms-playwright\n",
        "Looks on macOS at:\n  ~/Library/Caches/ms-playwright\n",
        "and where PLAYWRIGHT_BROWSERS_PATH leads",
        "Source: https://playwright.dev/docs/browsers\n",
    ] {
        assert!(
            ran.results.contains(expected),
            "{expected}\n{}",
            ran.results
        );
    }
    let ran = home.run(&["rules", "explain", "npm-cache"]);
    assert!(ran.results.contains("\nSelected by default\n"));
    assert!(
        ran.results
            .contains("while one of these programs runs: npm\n")
    );
}

#[test]
fn a_rule_as_a_document_has_all_its_fields() {
    let home = MadeUpHome::new();
    let (code, document) = home.run_json(&["rules", "explain", "playwright-browsers"]);
    assert_eq!(code, 0);
    let rules = document["rules"].as_array().unwrap();
    assert_eq!(rules.len(), 1);
    let rule = &rules[0];
    assert_eq!(rule["id"], "playwright-browsers");
    assert_eq!(rule["name"], "Playwright browsers");
    assert_eq!(rule["family"], "dev");
    assert_eq!(rule["risk"], "costly");
    assert_eq!(
        rule["systems"],
        serde_json::json!(["linux", "macos", "windows"])
    );
    let first = serde_json::json!({ "system": "linux", "path": "~/.cache/ms-playwright" });
    assert_eq!(rule["paths"][0], first);
    assert!(rule["source"].as_array().unwrap().len() > 1);
    assert!(rule["caution"].as_str().unwrap().contains("npx playwright"));
    assert_eq!(rule["running"], serde_json::json!([]));
    assert_eq!(rule["min_age_days"], 0);
    let (_, document) = home.run_json(&["rules", "explain", "npm-cache"]);
    let rule = &document["rules"][0];
    assert_eq!(rule["caution"], Value::Null);
    assert_eq!(rule["running"], serde_json::json!(["npm"]));
}

#[test]
fn an_unknown_rule_gives_2_and_the_nearest_names() {
    let home = MadeUpHome::new();
    for (id, nearest) in [
        ("chrome", "The nearest names are: chrome-cache"),
        ("npm-cahce", "npm-cache"),
        ("nothing-like-it\u{1b}[2J", "'deepwash rules' lists"),
    ] {
        let ran = home.run(&["rules", "explain", id]);
        assert_eq!(ran.code, 2, "{id}");
        assert!(ran.messages.contains(nearest), "{}", ran.messages);
        assert!(!ran.messages.contains('\u{1b}') && ran.results.is_empty());
    }
    let (code, document) = home.run_json(&["rules", "explain", "chrome"]);
    assert_eq!(code, 2);
    let message = document["errors"][0]["message"].as_str().unwrap();
    assert!(message.contains("chrome-cache"), "{message}");
}

#[test]
fn rules_refuses_apply() {
    let home = MadeUpHome::new();
    let cache = home.create_cache();
    for arguments in [
        &["rules", "--apply"][..],
        &["rules", "list", "--yes"],
        &["rules", "explain", "pnpm-cache", "--dry-run"],
        &["rules", "/tmp/x"],
        &["rules", "--select", "pnpm-cache"],
    ] {
        let ran = home.run(arguments);
        assert_eq!(ran.code, 2, "{arguments:?}");
        assert!(ran.messages.contains("error: "), "{}", ran.messages);
    }
    assert!(is_there(&cache));
}
