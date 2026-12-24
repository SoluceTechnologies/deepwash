use deepwash_core::run_lock::lock;
use deepwash_fake_engine::{STOPPED, Stock};
use serde_json::json;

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
    assert_eq!(item["result"]["outcome"], "removed");
    assert_eq!(document["totals"]["removal"]["removed"], 3);
}

#[test]
fn a_run_with_nothing_ticked_removes_nothing() {
    let (home, engine) = (MadeUpHome::new(), Stock::empty().serve());
    let ran = run(&home, &engine, &["--apply", "--yes"]);
    assert_eq!(ran.code, 0, "{}", ran.messages);
    assert!(ran.results.contains("no item is ticked"), "{}", ran.results);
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

#[test]
fn an_image_known_in_two_repositories_goes_name_by_name() {
    let digests = ["mirror:5000/shop@sha256:9", "shop@sha256:9"];
    let mut stock = Stock::usual();
    stock.images[2]["RepoDigests"] = json!(digests);
    let (home, engine) = (MadeUpHome::new(), stock.serve());
    let ran = run(&home, &engine, &["--apply", "--yes"]);
    assert_eq!(ran.code, 0, "{}", ran.results);
    assert!(ran.results.contains(&digests.join(", ")), "{}", ran.results);
    let changes = list_changes(&engine);
    let of_images = changes.iter().filter(|change| change.contains("/images/"));
    let expected = digests.map(|digest| format!("DELETE /images/{digest}"));
    assert_eq!(of_images.collect::<Vec<_>>(), expected.each_ref());
}
