use serde_json::{Value, json};

use super::fixtures::find_made_up_home_for_engines;
use super::two_engines::TwoEngines;
use crate::exit::Exit;

const TOO_OLD: &str = "older than Docker 23";

#[test]
fn an_engine_that_is_left_out_is_named_wherever_a_person_decides() {
    let name = "commands::tests::unusable_engines::an_engine_that_is_left_out_is_named_wherever_a_person_decides";
    if find_made_up_home_for_engines(name).is_none() {
        return;
    }
    let engines = TwoEngines::start();
    engines.first.describe_version("1.40");
    let applied = engines.talk(&["--apply"], Some("y")).unwrap();
    assert_eq!(applied.exit, Exit::Success, "{}", applied.messages);
    assert_eq!(engines.count_changes(), [0, 3]);
    let named = format!("Docker engine 'default' at {}", engines.first.host);
    let warning = format!("one engine is left out: {named}: this engine is {TOO_OLD}");
    assert!(applied.messages.contains(&warning), "{}", applied.messages);
    let line = format!("Left out, nothing goes from it: {named}\n");
    assert_eq!(applied.results.matches(&line).count(), 1);
    assert_eq!(applied.messages.matches(&line).count(), 1);
    let (_, after_the_totals) = applied.results.split_once("Selected: ").unwrap();
    assert!(after_the_totals.contains(&line), "{after_the_totals}");
}

#[test]
fn a_preview_offers_nothing_of_an_engine_that_is_too_old() {
    let name =
        "commands::tests::unusable_engines::a_preview_offers_nothing_of_an_engine_that_is_too_old";
    if find_made_up_home_for_engines(name).is_none() {
        return;
    }
    let engines = TwoEngines::start();
    engines.first.describe_version("1.40");
    engines.second.describe_version("1.40");
    for options in [&[][..], &["--stopped-older-than", "0"]] {
        let shown = engines.talk(options, None).unwrap();
        assert_eq!(shown.exit, Exit::Success);
        assert!(!shown.results.contains("[x]  "), "{}", shown.results);
        assert!(!shown.results.contains("Use --apply"), "{}", shown.results);
        assert!(shown.results.contains(TOO_OLD), "{}", shown.results);
        assert!(!shown.results.contains("--select"), "{}", shown.results);
    }
    let shown = engines.talk(&["--json"], None).unwrap().results;
    let document: Value = serde_json::from_str(&shown).unwrap();
    assert_eq!(document["items"], json!([]));
    assert_eq!(document["totals"]["ticked"], 0);
    for item in document["skipped"].as_array().unwrap() {
        let reason = item["reason"].as_str().unwrap();
        assert!(reason.contains(TOO_OLD), "{reason}");
    }
}

#[test]
fn a_preview_of_everything_warns_once_about_an_engine_that_is_too_old() {
    let name = "commands::tests::unusable_engines::a_preview_of_everything_warns_once_about_an_engine_that_is_too_old";
    if find_made_up_home_for_engines(name).is_none() {
        return;
    }
    let engines = TwoEngines::start();
    engines.first.describe_version("1.40");
    let shown = engines.talk_to_the_first(&["--all"], None).unwrap();
    assert_eq!(shown.exit, Exit::Success, "{}", shown.messages);
    assert!(
        !shown.messages.contains("is not selected"),
        "{}",
        shown.messages
    );
    assert!(!shown.results.contains("--exclude"), "{}", shown.results);
    let document = engines
        .talk_to_the_first(&["--all", "--json"], None)
        .unwrap();
    let document: Value = serde_json::from_str(&document.results).unwrap();
    assert_eq!(document["errors"], json!([]));
    assert_eq!(document["totals"]["ticked"], 0);
}
