use deepwash_fake_engine::Stock;

use super::support::{list_ticked, run, run_json};
use crate::support::MadeUpHome;

#[test]
fn what_an_age_hides_is_explained() {
    let (home, engine) = (MadeUpHome::new(), Stock::usual().serve());
    let shown = run(&home, &engine, &["--older-than", "3"]).results;
    let expected = "Hidden by the filters: 9 items, 8 of them because the engine does not say when they were last used";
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
