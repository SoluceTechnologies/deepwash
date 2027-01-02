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
        let row = format!("] {} ", rule.id);
        let is_its_row = |line: &str| line.contains(&row) && line.ends_with(&rule.name);
        let is_listed = list.results.lines().any(is_its_row);
        assert_eq!(is_listed, is_of_this_system, "{}", rule.id);
    }
    let others = book.iterate_for(System::MacOs).count();
    let expected = format!("{others} for macOS");
    let counts = if cfg!(target_os = "macos") {
        format!("{others} rules for macOS")
    } else {
        expected
    };
    assert!(list.results.contains(&counts), "{}", list.results);
    let legend = "[ ] not selected by default: 'rules explain' says why\n";
    assert!(list.results.contains(legend), "{}", list.results);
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
fn rules_explain_says_what_and_why_then_the_places_then_the_sources() {
    let home = MadeUpHome::new();
    let find_places = |text: &str, expected: &[&str]| {
        let places = expected.iter().map(|part| {
            let place = text.find(part);
            place.unwrap_or_else(|| panic!("{part}\n{text}"))
        });
        let places: Vec<usize> = places.collect();
        assert!(places.is_sorted(), "{places:?}\n{text}");
    };
    let own = name_own_system();
    let ran = home.run(&["rules", "explain", "playwright-browsers"]);
    assert_eq!(ran.code, 0, "{}", ran.messages);
    let first_places = format!("\nLooks on {own} at:\n");
    find_places(
        &ran.results,
        &[
            "playwright-browsers  Playwright browsers\n",
            "Family: Developer tools\n",
            "Not selected by default: these browsers run the tests of your projects",
            "Left alone while it holds a name that starts with: mcp-\n",
            &first_places,
            "\nSources:\n  https://playwright.dev/docs/browsers\n  observed with Playwright",
        ],
    );
    let first = ran.results.find("Looks on ").unwrap();
    assert!(ran.results[first..].starts_with(&first_places[1..]));
    assert_eq!(ran.results.matches("Looks on ").count(), 3);
    for path in [
        "  ~/.cache/ms-playwright\n",
        "  ~/Library/Caches/ms-playwright\n",
    ] {
        assert!(ran.results.contains(path), "{path}\n{}", ran.results);
    }
    let ran = home.run(&["rules", "explain", "npm-cache"]);
    find_places(
        &ran.results,
        &[&first_places, "and where npm_config_cache leads"],
    );
    let ran = home.run(&["rules", "explain", "chrome-cache"]);
    find_places(
        &ran.results,
        &[
            "\nSelected by default: the program makes it again by itself\n",
            "while one of these programs runs: chrome, ",
            &first_places,
            "\nSources:\n",
        ],
    );
    let grouped = "  in ~/.config/google-chrome/*: Cache, Code Cache, GPUCache";
    assert!(ran.results.contains(grouped), "{}", ran.results);
}

fn name_own_system() -> &'static str {
    match System::CURRENT {
        System::Linux => "Linux",
        System::MacOs => "macOS",
        System::Windows => "Windows",
    }
}

#[test]
fn the_name_of_a_rule_alone_leads_to_its_explanation() {
    let home = MadeUpHome::new();
    for (words, form) in [
        (&["npm-cache"][..], "'deepwash rules explain npm-cache'"),
        (&["x y\u{1b}[2J"], "'deepwash rules explain ID'"),
        (&[""], "'deepwash rules explain ID'"),
        (&["explian", "npm-cache"], "'deepwash rules explain ID'"),
        (&["show", "npm-cache"], "'deepwash rules explain ID'"),
    ] {
        let ran = home.run(&[&["rules"], words].concat());
        assert_eq!(ran.code, 2);
        assert!(ran.messages.contains(form), "{}", ran.messages);
    }
    assert_eq!(home.run(&["rules", "help"]).code, 0);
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
    assert_eq!(rule["risk"], "data");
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
    assert_eq!(rule["unless_it_holds"], serde_json::json!(["mcp-"]));
    let (_, document) = home.run_json(&["rules", "explain", "pnpm-cache"]);
    let rule = &document["rules"][0];
    assert_eq!(rule["caution"], Value::Null);
    assert_eq!(rule["running"], serde_json::json!(["pnpm"]));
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

#[test]
fn a_rule_with_a_command_shows_it_on_every_system() {
    let home = MadeUpHome::new();
    let ran = home.run(&["rules", "explain", "apt-clean"]);
    for text in [
        "Not selected by default: its command needs the rights of the administrator\n",
        "Runs on Linux, as the administrator:\n  apt-get -o Dir::Cache::Archives=/var/cache/apt/archives clean\n  It empties /var/cache/apt/archives\n",
    ] {
        assert!(ran.results.contains(text), "{text}\n{}", ran.results);
    }
    let ran = home.run(&["rules", "explain", "snap-old-revisions"]);
    let snap = "  snap remove --revision=REVISION NAME\n  It removes /var/lib/snapd/snaps/NAME_REVISION.snap\n  It may also change /var/snap/NAME/REVISION, ~/snap/NAME/REVISION\n";
    assert!(ran.results.contains(snap), "{}", ran.results);
    let ran = home.run(&["rules", "explain", "pnpm-store-prune"]);
    assert!(ran.results.contains("A pnpm.cmd is not"), "{}", ran.results);
    let (_, document) = home.run_json(&["rules", "explain", "apk-cache-clean"]);
    assert_eq!(
        document["rules"][0]["commands"],
        serde_json::json!([{
            "system": "linux",
            "command": ["apk", "--cache-dir", "/var/cache/apk", "cache", "clean"],
            "folder": "/var/cache/apk",
            "also_changes": [],
            "administrator": true,
        }])
    );
    assert_eq!(document["rules"][0]["paths"], serde_json::json!([]));
}

#[test]
fn what_is_selected_by_default_is_said_in_the_same_way_on_every_system() {
    let home = MadeUpHome::new();
    for (id, sentence) in [
        (
            "apt-clean",
            "Not selected by default: its command needs the rights of the administrator\n",
        ),
        (
            "component-store",
            "Not selected by default: the previous version of an update goes at once",
        ),
        (
            "uv-cache-clean",
            "Not selected by default: packages are downloaded again",
        ),
        ("npm-cache", "Selected by default"),
        ("trash", "Not selected by default: "),
    ] {
        let ran = home.run(&["rules", "explain", id]);
        let mut lines = ran.results.lines().skip(2);
        let line = format!("{}\n", lines.next().unwrap());
        assert!(line.starts_with(sentence), "{id}: {}", ran.results);
        assert_eq!(
            ran.results
                .to_lowercase()
                .matches("selected by default")
                .count(),
            1
        );
    }
}
