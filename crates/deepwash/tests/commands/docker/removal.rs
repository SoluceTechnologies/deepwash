use deepwash_core::run_lock::lock;
use deepwash_fake_engine::{STOPPED, Stock};

use super::support::{list_changes, run, run_json};
use crate::support::MadeUpHome;

#[test]
fn the_default_selection_goes_and_the_rest_stays() {
    let (home, engine) = (MadeUpHome::new(), Stock::usual().serve());
    let ran = run(&home, &engine, &["--apply", "--yes"]);
    assert_eq!(ran.code, 0, "{} {}", ran.results, ran.messages);
    let container = format!("DELETE /containers/{STOPPED}");
    assert_eq!(
        list_changes(&engine),
        [
            &container,
            "DELETE /images/sha256:0ld0ld0ld0ld",
            "POST /build/prune"
        ]
    );
    let removed = format!("removed  shop-web-1  2.1 MB\n         container:{STOPPED}@");
    assert!(ran.results.contains(&removed), "{}", ran.results);
    assert!(ran.results.contains("Removed 3 items"), "{}", ran.results);
    let history = home.run(&["history"]).results;
    assert!(history.contains("shop-web-1"), "{history}");
    let id = format!("\n         container:{STOPPED}@");
    assert!(history.contains(&id), "{history}");
}

#[test]
fn the_document_of_a_removal_names_the_engine() {
    let (home, engine) = (MadeUpHome::new(), Stock::usual().serve());
    let (code, document) = run_json(&home, &engine, &["--apply", "--yes"]);
    assert_eq!(code, 0, "{document}");
    assert_eq!(document["command"], "docker");
    assert_eq!(document["dry_run"], false);
    let described = &document["engines"][0];
    assert_eq!(described["name"], engine.host);
    assert_eq!(described["address"], engine.host);
    assert_eq!(described["kind"], "docker");
    assert_eq!(described["local"], true);
    assert_eq!(described["problem"], serde_json::Value::Null);
    let item = &document["items"][0];
    assert_eq!(item["kind"], "container");
    assert_eq!(item["engine"], engine.host);
    assert_eq!(item["tool"], "docker");
    assert_eq!(item["path"], serde_json::Value::Null);
    assert_eq!(item["project"], "shop");
    assert_eq!(item["last_changed"], serde_json::Value::Null);
    assert!(item["last_used"].as_i64().unwrap() > 1_000_000_000);
    assert_eq!(document["incomplete"], false);
    let image = &document["items"][1];
    assert_eq!(image["kind"], "image");
    assert_eq!(image["project"], serde_json::Value::Null);
    let history = home.command().args(["history", "--json"]).output().unwrap();
    let history: serde_json::Value = serde_json::from_slice(&history.stdout).unwrap();
    for record in history["runs"][0]["items"].as_array().unwrap() {
        assert_eq!(record["project"], serde_json::Value::Null, "{record}");
        assert!(["container", "image", "build_cache"].contains(&record["kind"].as_str().unwrap()));
    }
    assert_eq!(item["result"]["outcome"], "removed");
    assert_eq!(document["totals"]["removal"]["removed"], 3);
}

#[test]
fn a_run_with_nothing_ticked_removes_nothing() {
    let (home, engine) = (MadeUpHome::new(), Stock::empty().serve());
    let ran = run(&home, &engine, &["--apply", "--yes"]);
    assert_eq!(ran.code, 0, "{}", ran.messages);
    assert!(
        ran.results.contains("no item is selected"),
        "{}",
        ran.results
    );
    assert_eq!(list_changes(&engine), [""; 0]);
}

#[test]
fn a_run_waits_for_no_other_one() {
    let (home, engine) = (MadeUpHome::new(), Stock::usual().serve());
    let _held = lock(&home.locate_dirs()).unwrap();
    let ran = run(&home, &engine, &["--apply", "--yes"]);
    assert_eq!(ran.code, 3);
    assert!(ran.messages.contains("another run"), "{}", ran.messages);
    assert_eq!(engine.list_requests(), [""; 0]);
}
