use deepwash_fake_engine::{ANONYMOUS_VOLUME, RUNNING, STOPPED, Stock};

use super::support::{find_item, list_changes, run, run_json};
use crate::support::MadeUpHome;

#[test]
fn all_in_script_needs_confirm_with_engine_name() {
    let (home, engine) = (MadeUpHome::new(), Stock::usual().serve());
    for options in [
        &["--all", "--apply"][..],
        &["--all", "--apply", "--yes"],
        &["--all", "--apply", "--yes", "--confirm", "default"],
        &["--all", "--apply", "--yes", "--confirm", ""],
        &["--all", "--apply", "--dry-run", "--confirm", "default"],
    ] {
        let ran = run(&home, &engine, options);
        assert_eq!(ran.code, 2, "{options:?} {}", ran.messages);
        assert!(ran.messages.contains("--confirm"), "{}", ran.messages);
        assert!(ran.messages.contains(&engine.host), "{}", ran.messages);
        assert_eq!(engine.list_requests(), [""; 0], "{options:?}");
        assert_eq!(run_json(&home, &engine, options).0, 2);
    }
    let confirmed = ["--all", "--apply", "--yes", "--confirm", &engine.host];
    let ran = run(&home, &engine, &confirmed);
    assert_eq!(ran.code, 0, "{} {}", ran.results, ran.messages);
    assert_eq!(
        list_changes(&engine),
        [
            &format!("DELETE /containers/{RUNNING}"),
            &format!("DELETE /containers/{STOPPED}"),
            "DELETE /images/sha256:0ld0ld0ld0ld",
            "DELETE /images/shop/web:1",
            "DELETE /images/shop/api:1",
            "DELETE /images/tools:2",
            "DELETE /images/tools:latest",
            "DELETE /networks/net-shop",
            "DELETE /volumes/shop_data",
            &format!("DELETE /volumes/{ANONYMOUS_VOLUME}"),
            "POST /build/prune",
            "POST /build/prune",
        ]
        .map(ToString::to_string)
    );
}

#[test]
fn the_review_of_everything_counts_what_runs_and_what_is_unique() {
    let (home, engine) = (MadeUpHome::new(), Stock::usual().serve());
    let shown = run(&home, &engine, &["--all"]).results;
    for expected in [
        "Selected: 11 items",
        "Containers that run now and will be stopped: 1",
        "Volumes, which hold data that may exist nowhere else: 2",
        "Own files of the selected containers, lost for good: 4.2 MB",
    ] {
        assert!(shown.contains(expected), "{expected:?} is not in {shown}");
    }
    assert!(!shown.contains("--select"), "{shown}");
    assert!(shown.contains("give the last line below it, its identifier, to --exclude"));
}

#[test]
fn everything_but_an_excluded_item_leaves_what_it_uses() {
    let (home, engine) = (MadeUpHome::new(), Stock::usual().serve());
    let kept = format!("container:{STOPPED}@{}", engine.host);
    let options = ["--all", "--exclude", &kept];
    let (code, document) = run_json(&home, &engine, &options);
    assert_eq!(code, 0, "{document}");
    assert_eq!(document["errors"].as_array().unwrap().len(), 0);
    for (name, is_ticked) in [
        ("shop-web-1", false),
        ("shop/web:1", false),
        ("shop_default", false),
        ("shop_data", false),
        ("shop-api-1", true),
        ("shop/api:1", true),
        ("tools:2, tools:latest", true),
    ] {
        let item = find_item(&document, name);
        assert_eq!(item["ticked"], is_ticked, "{item}");
    }
    let reasons = find_item(&document, "shop/web:1")["reasons_not_ticked"].to_string();
    let expected = "what uses it stays: shop-web-1";
    assert!(reasons.contains(expected), "{reasons}");
}

#[test]
fn combinations_without_a_clear_meaning_are_refused() {
    let (home, engine) = (MadeUpHome::new(), Stock::usual().serve());
    for options in [
        &["--all", "--select", "image:x@y"][..],
        &["--all", "--min-size", "1G"],
        &["--all", "--older-than", "3"],
        &["--all", "--stopped-older-than", "3"],
        &["--all", "--cache-older-than", "3"],
        &["--confirm", "default", "--apply"],
        &["--all", "--confirm", "default"],
        &["--yes"],
    ] {
        let ran = run(&home, &engine, options);
        assert_eq!(ran.code, 2, "{options:?} {}", ran.messages);
        let named = options.iter().find(|option| **option != "--all").unwrap();
        assert!(ran.messages.contains(*named), "{}", ran.messages);
        assert_eq!(engine.list_requests(), [""; 0], "{options:?}");
    }
}
