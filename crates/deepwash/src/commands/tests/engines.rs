use deepwash_fake_engine::{Reply, STOPPED};
use serde_json::{Value, json};

use super::fixtures::{Streams, find_made_up_home_for_engines, open_console};
use super::two_engines::TwoEngines;
use crate::commands::history::show_history;
use crate::exit::Exit;

fn read_history() -> String {
    let (mut results, mut messages) = (Vec::new(), Vec::new());
    let streams = Streams {
        results: &mut results,
        messages: &mut messages,
        are_results_on_screen: true,
    };
    show_history(&mut open_console(streams, false, None)).unwrap();
    String::from_utf8(results).unwrap()
}

#[test]
fn each_engine_has_its_own_section_and_one_question_covers_both() {
    let name =
        "commands::tests::engines::each_engine_has_its_own_section_and_one_question_covers_both";
    if find_made_up_home_for_engines(name).is_none() {
        return;
    }
    let engines = TwoEngines::start();
    let refused = engines.talk(&["--apply"], Some("n")).unwrap();
    assert_eq!(refused.exit, Exit::Success);
    let first = refused.results.find("Docker engine 'default' at");
    let second = refused.results.find("Docker engine 'other' at");
    assert!(first.is_some() && first < second, "{}", refused.results);
    assert_eq!(engines.count_changes(), [0, 0]);

    let accepted = engines.talk(&["--apply"], Some("y")).unwrap();
    assert_eq!(accepted.exit, Exit::Success, "{}", accepted.results);
    assert_eq!(engines.count_changes(), [3, 3]);
    assert_eq!(accepted.messages.matches("[y/N]").count(), 1);
    let question = "Permanently remove 6 items";
    assert!(
        accepted.messages.contains(question),
        "{}",
        accepted.messages
    );
    assert!(accepted.results.contains("Removed 6 items"));
    let history = read_history();
    assert_eq!(history.matches("removed 6 items").count(), 1, "{history}");
}

#[test]
fn an_engine_that_fails_does_not_stop_the_other() {
    let name = "commands::tests::engines::an_engine_that_fails_does_not_stop_the_other";
    if find_made_up_home_for_engines(name).is_none() {
        return;
    }
    let mut engines = TwoEngines::start();
    engines.first.reply(
        "/images/json",
        Reply::Json(500, json!({ "message": "broken" })),
    );
    let shown = engines.talk(&[], None).unwrap();
    assert_eq!(shown.exit, Exit::Success);
    assert!(shown.messages.contains("left out"), "{}", shown.messages);
    assert!(shown.messages.contains("'default'"), "{}", shown.messages);
    assert!(shown.results.contains("'other'"), "{}", shown.results);
    let endpoints = engines.list_endpoints();
    assert_eq!(endpoints.len(), 2);

    let document = engines.talk(&["--json"], None).unwrap().results;
    let document: Value = serde_json::from_str(&document).unwrap();
    assert!(document["notes"].to_string().contains("left out"));
    let listed = document["engines"].as_array().unwrap();
    let find = |name: &str| listed.iter().find(|engine| engine["name"] == name).unwrap();
    assert!(
        find("default")["problem"]
            .as_str()
            .unwrap()
            .contains("broken")
    );
    assert_eq!(find("other")["problem"], Value::Null);

    engines.second.stop();
    let failed = engines.talk(&["--json"], None).unwrap();
    assert_eq!(failed.exit, Exit::Unavailable, "{}", failed.results);
}

#[test]
fn a_failure_in_one_engine_leaves_the_removal_of_the_other_whole() {
    let name =
        "commands::tests::engines::a_failure_in_one_engine_leaves_the_removal_of_the_other_whole";
    if find_made_up_home_for_engines(name).is_none() {
        return;
    }
    let engines = TwoEngines::start();
    let route = format!("DELETE /containers/{STOPPED}");
    engines
        .first
        .reply(&route, Reply::Json(409, json!({ "message": "busy" })));
    let applied = engines.talk(&["--apply", "--yes", "--json"], None).unwrap();
    assert_eq!(applied.exit, Exit::SomeFailed);
    let document: Value = serde_json::from_str(&applied.results).unwrap();
    let removal = &document["totals"]["removal"];
    assert_eq!(
        (&removal["removed"], &removal["failed"]),
        (&json!(5), &json!(1))
    );
    assert_eq!(engines.count_changes(), [3, 3]);
}

#[test]
fn everything_needs_exactly_one_engine() {
    let name = "commands::tests::engines::everything_needs_exactly_one_engine";
    if find_made_up_home_for_engines(name).is_none() {
        return;
    }
    let engines = TwoEngines::start();
    for arguments in [
        &["--all"][..],
        &["--all", "--apply", "--yes", "--confirm", "default"],
    ] {
        let failure = engines.talk(arguments, None).err().unwrap();
        assert_eq!(failure.exit, Exit::BadUsage, "{}", failure.message);
        for engine in [&engines.first, &engines.second] {
            let option = format!("--host {}", engine.host);
            assert!(failure.message.contains(&option), "{}", failure.message);
            assert_eq!(engine.list_requests(), [""; 0]);
        }
    }
}

#[test]
fn two_ways_to_one_engine_are_one_section() {
    let name = "commands::tests::engines::two_ways_to_one_engine_are_one_section";
    if find_made_up_home_for_engines(name).is_none() {
        return;
    }
    let engines = TwoEngines::start();
    engines.second.identify("one");
    let shown = engines.talk(&[], None).unwrap().results;
    assert_eq!(shown.matches("\nDocker engine").count(), 1, "{shown}");
}
