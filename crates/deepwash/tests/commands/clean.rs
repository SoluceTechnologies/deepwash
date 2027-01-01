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
    let larger = place("\n  Playwright browsers (rule playwright-browsers)\n    [ ]");
    let smaller = place("\n  pnpm cache (rule pnpm-cache)\n    [x]");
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

#[test]
fn a_cache_outside_the_home_is_listed_and_not_removed() {
    let home = MadeUpHome::new();
    let moved = home.sandbox.join("disk").join("npm");
    let cache = moved.join("_cacache");
    create_file(&cache.join("entry"), 30, 10);
    for arguments in [&["clean"][..], &["clean", "--apply", "--yes"]] {
        let mut command = home.command();
        let output = command.env("npm_config_cache", &moved).args(arguments);
        let output = output.output().unwrap();
        let text = String::from_utf8(output.stdout).unwrap();
        assert_eq!(output.status.code(), Some(0), "{text}");
        assert!(text.contains("[ ]"), "{text}");
        assert!(text.contains("npm_config_cache leads outside your home folder"));
        assert!(is_there(&cache.join("entry")));
    }
}

#[test]
fn a_rule_with_several_places_tells_their_count_and_their_sum() {
    let home = MadeUpHome::new();
    let usual = home.locate(&[".npm", "_cacache"]);
    let usual = if cfg!(windows) {
        home.locate_cache_folder()
            .join("npm-cache")
            .join("_cacache")
    } else {
        usual
    };
    let moved = home.locate(&[".own", "npm"]);
    create_file(&usual.join("entry"), 30, 40_000);
    create_file(&moved.join("_cacache").join("entry"), 30, 40_000);
    let mut command = home.command();
    let output = command
        .env("npm_config_cache", &moved)
        .arg("clean")
        .output();
    let text = String::from_utf8(output.unwrap().stdout).unwrap();
    assert!(
        text.contains("  npm cache (rule npm-cache): 2 items, "),
        "{text}"
    );
}
