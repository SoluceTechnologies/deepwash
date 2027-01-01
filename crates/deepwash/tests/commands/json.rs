use serde_json::Value;

use crate::refusals::Obstacle;
use crate::support::{MadeUpHome, is_there};

const ENVELOPE: [&str; 8] = [
    "schema_version",
    "command",
    "platform",
    "dry_run",
    "items",
    "skipped",
    "totals",
    "errors",
];

fn assert_is_envelope(document: &Value) {
    for key in ENVELOPE {
        assert!(document.get(key).is_some(), "{key} in {document}");
    }
    assert_eq!(document["schema_version"], 1);
    assert_eq!(document["platform"], std::env::consts::OS);
}

#[test]
fn json_envelope_of_a_preview() {
    let home = MadeUpHome::new();
    home.create_project_of("old", 30, 3_000_000);
    home.create_project_of("recent", 2, 10);
    home.create_refused_project("refused");
    let (code, document) = home.run_json(&["purge"]);
    assert_eq!(code, 0);
    assert_is_envelope(&document);
    assert_eq!(document["command"], "purge");
    assert_eq!(document["dry_run"], true);
    let items = document["items"].as_array().unwrap();
    assert_eq!(items.len(), 2);
    assert_eq!(items[0]["ticked"], true);
    assert_eq!(items[0]["name"], "target");
    assert_eq!(items[0]["risk"], "safe");
    assert!(items[0]["size"]["bytes"].as_u64().unwrap() >= 3_000_000);
    assert!(items[0]["last_changed"].as_i64().unwrap() > 1_000_000_000);
    assert_eq!(items[0]["last_used"], Value::Null);
    assert!(items[0]["project"].as_str().unwrap().ends_with("old"));
    assert_eq!(items[0]["kind"], Value::Null);
    assert_eq!(document["incomplete"], false);
    assert_eq!(items[0]["result"], Value::Null);
    assert_eq!(items[1]["ticked"], false);
    let reasons = items[1]["reasons_not_ticked"].as_array().unwrap();
    assert!(reasons[0].as_str().unwrap().contains("7 days"));
    let skipped = document["skipped"].as_array().unwrap();
    assert_eq!(skipped.len(), 1);
    assert!(skipped[0]["reason"].as_str().unwrap().contains("Git"));
    assert_eq!(document["totals"]["ticked"], 1);
    assert_eq!(document["totals"]["removal"], Value::Null);
    assert_eq!(document["errors"].as_array().unwrap().len(), 0);
}

#[test]
fn json_stays_one_document_when_an_item_fails() {
    let home = MadeUpHome::new();
    let stuck = home.create_project("stuck");
    let free = home.create_project("free");
    let Some(_obstacle) = Obstacle::create(&stuck) else {
        return;
    };
    let (code, document) = home.run_json(&["purge", "--apply"]);
    assert_eq!(code, 1);
    assert_is_envelope(&document);
    assert_eq!(document["dry_run"], false);
    assert_eq!(document["incomplete"], false);
    assert_eq!(document["totals"]["removal"]["removed"], 1);
    assert_eq!(document["totals"]["removal"]["failed"], 1);
    let errors = document["errors"].as_array().unwrap();
    assert_eq!(errors.len(), 1);
    assert!(errors[0]["id"].as_str().unwrap().contains("stuck"));
    let outcomes: Vec<&str> = document["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["result"]["outcome"].as_str().unwrap())
        .collect();
    assert!(outcomes.contains(&"removed") && outcomes.contains(&"failed"));
    assert!(!is_there(&free));
}

#[test]
fn an_error_is_a_document_too() {
    let home = MadeUpHome::new();
    home.write_config("keep = [");
    for (arguments, code, command) in [
        (&["purge", "--apply"][..], 3, Some("purge")),
        (&["purge", "--yes"], 2, Some("purge")),
        (&["purge", "--unknown"], 2, Some("purge")),
        (&["purge", "missing"], 2, Some("purge")),
        (&["purge", "-e"], 2, Some("purge")),
        (&["clean", "-e"], 2, Some("clean")),
        (&["clean", "--apply"], 3, Some("clean")),
        (&["rules", "--apply"], 2, Some("rules")),
        (&["docker"], 3, Some("docker")),
        (&["docker", "--full"], 2, Some("docker")),
        (&["completion", "bash"], 2, Some("completion")),
        (&["nonsense"], 2, None),
        (&["--apply"], 2, None),
    ] {
        let (found_code, document) = home.run_json(arguments);
        assert_eq!(found_code, code, "{arguments:?} {document}");
        assert_eq!(document["command"].as_str(), command, "{arguments:?}");
        if command == Some("rules") {
            continue;
        }
        assert_is_envelope(&document);
        let message = document["errors"][0]["message"].as_str().unwrap();
        assert!(!message.is_empty() && !message.contains('\u{1b}'));
    }
}

#[test]
fn a_misspelled_request_for_a_document_gives_one_too() {
    let home = MadeUpHome::new();
    for option in ["--json=true", "--json=false", "--json="] {
        let ran = home.run(&["purge", option]);
        assert_eq!(ran.code, 2, "{option}");
        let document: Value = serde_json::from_str(&ran.results).unwrap();
        assert_is_envelope(&document);
        let message = document["errors"][0]["message"].as_str().unwrap();
        assert!(message.contains("--json"), "{message}");
    }
}

#[test]
fn warnings_are_in_the_document() {
    let home = MadeUpHome::new();
    home.write_config("kep = []");
    let (_, document) = home.run_json(&["purge"]);
    let notes = document["notes"].to_string();
    assert!(notes.contains("'kep'"), "{notes}");
}

#[test]
fn only_a_document_about_items_speaks_of_a_dry_run_and_of_what_is_missing() {
    let home = MadeUpHome::new();
    for command in ["history", "config"] {
        let (code, document) = home.run_json(&[command]);
        assert_eq!(code, 0);
        for key in ["dry_run", "incomplete"] {
            assert!(document.get(key).is_none(), "{key} in {document}");
        }
    }
    home.write_config("keep = [");
    for (arguments, expected) in [
        (&["config"][..], 3),
        (&["config", "--apply"], 2),
        (&["history", "--yes"], 2),
        (&["history", "--unknown"], 2),
        (&["rules", "--apply"], 2),
        (&["rules", "explain", "x"], 2),
    ] {
        let (code, document) = home.run_json(arguments);
        assert_eq!(code, expected, "{arguments:?}");
        assert!(
            document.get("dry_run").is_none(),
            "{arguments:?} {document}"
        );
        assert!(!document["errors"].as_array().unwrap().is_empty());
    }
    let (_, refused) = home.run_json(&["purge", "missing"]);
    assert_eq!(refused["dry_run"], true);
    assert!(refused.get("incomplete").is_none(), "{refused}");
}

#[cfg(unix)]
#[test]
fn a_list_from_which_something_is_missing_says_so() {
    use std::fs::{Permissions, create_dir_all, read_dir, set_permissions};
    use std::os::unix::fs::PermissionsExt;

    let home = MadeUpHome::new();
    let closed = home.locate(&["Projects", "closed"]);
    create_dir_all(&closed).unwrap();
    set_permissions(&closed, Permissions::from_mode(0o000)).unwrap();
    let is_closed = read_dir(&closed).is_err();
    let (_, document) = home.run_json(&["purge"]);
    set_permissions(&closed, Permissions::from_mode(0o755)).unwrap();
    if !is_closed {
        return crate::support::report_not_run("this account can read every folder");
    }
    assert_eq!(document["incomplete"], true, "{document}");
}

#[test]
fn a_run_that_failed_never_calls_its_list_whole() {
    let home = MadeUpHome::new();
    home.create_project("app");
    home.write_config("keep = [");
    let (code, document) = home.run_json(&["purge", "--apply"]);
    assert_eq!(code, 3);
    assert_eq!(document["incomplete"], true, "{document}");
}
