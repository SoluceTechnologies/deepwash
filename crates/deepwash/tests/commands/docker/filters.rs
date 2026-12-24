use deepwash_fake_engine::Stock;
use serde_json::{Value, json};

use super::support::{list_ticked, run, run_json};
use crate::support::MadeUpHome;

#[test]
fn what_an_age_hides_is_explained() {
    let (home, engine) = (MadeUpHome::new(), Stock::usual().serve());
    let shown = run(&home, &engine, &["--older-than", "3"]).results;
    let expected = "Hidden by the filters: 9 items, 7 of them because the engine does not say when they were last used, 1 of them because a container that has not stopped has no such age";
    assert!(shown.contains(expected), "{shown}");
    let (_, document) = run_json(&home, &engine, &["--older-than", "3"]);
    assert_eq!(document["totals"]["hidden"], 9);
    let help = home.run(&["docker", "--help"]).results;
    let help: Vec<&str> = help.split_whitespace().collect();
    let help = help.join(" ");
    assert!(
        help.contains("hides every image, volume and network, because an engine does not say when they were last used"),
        "{help}"
    );
}

#[test]
fn a_size_hides_what_is_small_or_not_known() {
    let (home, engine) = (MadeUpHome::new(), Stock::usual().serve());
    let (_, document) = run_json(&home, &engine, &["--min-size", "100M"]);
    let items = document["items"].as_array().unwrap();
    assert_eq!(items.len(), 2, "{document}");
    let hidden = document["totals"]["hidden"].as_u64().unwrap();
    assert_eq!(hidden, 9);
}

#[test]
fn the_ages_of_containers_and_cache_come_from_the_options_then_the_config() {
    let (home, engine) = (MadeUpHome::new(), Stock::usual().serve());
    let ages = ["--stopped-older-than", "100000", "--cache-older-than", "0"];
    let (_, document) = run_json(&home, &engine, &ages);
    let ticked = list_ticked(&document);
    assert!(!ticked.contains(&"shop-web-1"), "{ticked:?}");
    let every = "every unused record, including those made after this scan";
    assert!(ticked.contains(&every), "{ticked:?}");
    home.write_config("stopped_days = 100000");
    let (_, document) = run_json(&home, &engine, &[]);
    assert!(!list_ticked(&document).contains(&"shop-web-1"));
    let (_, document) = run_json(&home, &engine, &["--stopped-older-than", "0"]);
    assert!(list_ticked(&document).contains(&"shop-web-1"));
}

fn list_names(document: &Value) -> Vec<&str> {
    let items = document["items"].as_array().unwrap().iter();
    items.map(|item| item["name"].as_str().unwrap()).collect()
}

#[test]
fn an_age_counts_with_the_clock_of_the_engine() {
    let (home, engine) = (MadeUpHome::new(), Stock::usual().serve());
    for (time, passes) in [
        ("2024-03-05T10:20:30Z", false),
        ("2024-03-31T10:20:29Z", false),
        ("2024-03-31T10:20:31Z", true),
    ] {
        engine.tell_time(time);
        let (_, document) = run_json(&home, &engine, &["--older-than", "30"]);
        let is_shown = list_names(&document).contains(&"shop-web-1");
        assert_eq!(is_shown, passes, "{time} {document}");
    }
}

#[test]
fn without_the_time_of_the_engine_an_age_hides_everything() {
    let (home, engine) = (MadeUpHome::new(), Stock::usual().serve());
    engine.answer("/info", json!({ "ID": "made-up-identifier" }));
    for options in [
        &["--older-than", "1"][..],
        &["--older-than", "0"],
        &["--older-than", "1", "--cache-older-than", "0"],
        &["--older-than", "1", "--apply", "--yes"],
    ] {
        let (_, document) = run_json(&home, &engine, options);
        assert_eq!(list_names(&document), [""; 0], "{options:?}");
    }
    assert_eq!(engine.list_changes(), [""; 0]);
    let shown = run(&home, &engine, &["--older-than", "1"]).results;
    let expected = "because the engine does not tell its time";
    assert!(shown.contains(expected), "{shown}");
}

#[test]
fn a_row_that_takes_later_records_has_no_age() {
    let mut stock = Stock::usual();
    stock.cache.pop();
    let (home, engine) = (MadeUpHome::new(), stock.serve());
    let every_record = ["--older-than", "3", "--cache-older-than", "0"];
    let (_, document) = run_json(&home, &engine, &every_record);
    assert_eq!(list_names(&document), ["shop-web-1"]);
    let shown = run(&home, &engine, &every_record).results;
    assert!(
        shown.contains("because it also takes what is made after this scan"),
        "{shown}"
    );
    let (_, document) = run_json(&home, &engine, &["--older-than", "3"]);
    let expected = ["shop-web-1", "records unused for 7 days or more"];
    assert_eq!(list_names(&document), expected);
}

#[test]
fn filters_that_hide_everything_say_so() {
    let (home, engine) = (MadeUpHome::new(), Stock::usual().serve());
    let shown = run(&home, &engine, &["--min-size", "900G"]).results;
    assert!(
        shown.contains("Nothing here passes the filters."),
        "{shown}"
    );
    assert!(!shown.contains("was found"), "{shown}");
    let shown = run(&home, &Stock::empty().serve(), &["--min-size", "9G"]).results;
    assert!(shown.contains("was found"), "{shown}");
}
