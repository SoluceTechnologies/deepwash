use serde_json::Value;

use crate::support::{MadeUpHome, NOTHING_REMOVED, create_file, is_there};

#[test]
fn clean_lists_and_removes_nothing_by_itself() {
    let home = MadeUpHome::new();
    let (cache, costly) = (home.create_cache(), home.create_costly_cache());
    let target = home.create_project("app");
    let ran = home.run(&["clean"]);
    assert_eq!(ran.code, 0, "{}", ran.messages);
    assert_eq!(ran.messages, "");
    assert_eq!(ran.results.lines().last(), Some(NOTHING_REMOVED));
    let place = |text: &str| {
        let found = ran.results.find(text);
        found.unwrap_or_else(|| panic!("{text} in {}", ran.results))
    };
    let family = place("\nDeveloper tools\n");
    let larger = place("\n  Playwright browsers  playwright-browsers\n    [ ]");
    let smaller = place("\n  pnpm cache  pnpm-cache\n    [x]");
    assert!(family < larger && larger < smaller, "{}", ran.results);
    place(&home.identify_with("clean", &cache));
    place("not selected: these browsers run the tests of your projects");
    assert!(!ran.results.contains(target.to_str().unwrap()));
    for left in [&cache, &costly, &target] {
        assert!(is_there(left));
    }
    assert!(!is_there(&home.locate_dirs().state));
    assert!(!is_there(&home.locate_dirs().cache));
}

#[test]
fn clean_apply_yes_removes_the_ticked_caches_and_writes_the_journal() {
    let home = MadeUpHome::new();
    let (cache, costly) = (home.create_cache(), home.create_costly_cache());
    let beside = cache.with_file_name("pnpm-settings");
    create_file(&beside, 30, 10);
    let target = home.create_project("app");
    let id = home.identify_with("clean", &cache);
    let ran = home.run(&["clean", "--apply", "--yes"]);
    assert_eq!(ran.code, 0, "{}", ran.messages);
    assert!(ran.results.contains("Removed 1 item"), "{}", ran.results);
    assert!(!is_there(&cache));
    for left in [&costly, &beside, &target] {
        assert!(is_there(left));
    }
    let history = home.run(&["history"]);
    assert!(history.results.contains("clean: removed 1 item"));
    let (_, document) = home.run_json(&["history"]);
    let item = &document["runs"][0]["items"][0];
    assert_eq!(item["id"], id);
    assert_eq!(item["tool"], "clean");
    assert_eq!(item["rule"], "pnpm-cache");
    assert_eq!(item["name"], "pnpm cache");
    assert_eq!(item["project"], Value::Null);
    assert_eq!(item["kind"], Value::Null);
}

#[test]
fn a_script_removes_only_with_apply() {
    let home = MadeUpHome::new();
    let cache = home.create_cache();
    for arguments in [
        &["clean"][..],
        &["clean", "--json"],
        &["clean", "--no-tui"],
        &["clean", "--dry-run"],
    ] {
        assert_eq!(home.run(arguments).code, 0);
        assert!(is_there(&cache), "{arguments:?}");
    }
    assert_eq!(home.run(&["clean", "--yes"]).code, 2);
    assert!(is_there(&cache));
    assert_eq!(home.run(&["clean", "--apply"]).code, 0);
    assert!(!is_there(&cache));
}

#[test]
fn dry_run_wins_over_apply() {
    let home = MadeUpHome::new();
    let cache = home.create_cache();
    let ran = home.run(&["--apply", "--yes", "clean", "--dry-run"]);
    assert_eq!(ran.code, 0, "{}", ran.messages);
    assert!(ran.results.contains("--dry-run wins over --apply"));
    assert!(is_there(&cache));
    assert!(!is_there(&home.locate_dirs().state));
}

#[test]
fn a_costly_cache_needs_select() {
    let home = MadeUpHome::new();
    let costly = home.create_costly_cache();
    let id = home.identify_with("clean", &costly);
    let ran = home.run(&["clean", "--apply"]);
    assert!(
        ran.results.contains("no item is selected"),
        "{}",
        ran.results
    );
    assert!(is_there(&costly));
    let ran = home.run(&["clean", "--select", &id, "--apply"]);
    assert_eq!(ran.code, 0, "{}", ran.messages);
    assert!(!is_there(&costly));
}

#[test]
fn an_excluded_folder_stays_with_what_holds_it() {
    let home = MadeUpHome::new();
    let (cache, costly) = (home.create_cache(), home.create_costly_cache());
    let [excluded, selected] = [&cache, &costly].map(|cache| home.identify_with("clean", cache));
    let ran = home.run(&[
        "clean",
        "--select",
        &format!("{selected},{excluded}"),
        "--exclude",
        &excluded,
        "--apply",
    ]);
    assert_eq!(ran.code, 0, "{}", ran.messages);
    assert!(is_there(&cache) && !is_there(&costly));
}

#[test]
fn the_filters_hide_caches() {
    let home = MadeUpHome::new();
    let (cache, costly) = (home.create_cache(), home.create_costly_cache());
    for filter in [
        ["--min-size", "80K"],
        ["--min-size", "1G"],
        ["--older-than", "90"],
    ] {
        let arguments = [&["clean", "--apply"][..], &filter].concat();
        let ran = home.run(&arguments);
        assert_eq!(ran.code, 0, "{}", ran.messages);
        assert!(ran.results.contains("Hidden by the filters"));
        assert!(is_there(&cache) && is_there(&costly), "{filter:?}");
    }
}

#[test]
fn settings_that_cannot_be_used_stop_clean_apply() {
    let home = MadeUpHome::new();
    let cache = home.create_cache();
    for settings in ["keep = [", "kept = ['~/.cache']"] {
        home.write_config(settings);
        let preview = home.run(&["clean"]);
        assert_eq!(preview.code, 0);
        assert!(preview.messages.contains("--apply would be refused"));
        let ran = home.run(&["clean", "--apply", "--yes"]);
        assert_eq!(ran.code, 3, "{}", ran.results);
        assert!(is_there(&cache));
    }
}

#[test]
fn keep_list_protects_a_cache_from_clean() {
    let home = MadeUpHome::new();
    let cache = home.create_cache();
    for kept in [
        cache.clone(),
        cache.join("metadata"),
        home.locate_cache_folder(),
    ] {
        home.write_config(&format!("keep = ['{}']", kept.display()));
        let id = home.identify_with("clean", &cache);
        let ran = home.run(&["clean", "--apply", "--select", &id]);
        assert_eq!(ran.code, 3, "{}", ran.results);
        assert!(is_there(&cache.join("metadata").join("entry")));
    }
}
