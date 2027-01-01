use std::fs;

use crate::refusals::Obstacle;
use crate::support::MadeUpHome;

#[test]
fn history_lists_last_run() {
    let home = MadeUpHome::new();
    let empty = home.run(&["history"]);
    assert_eq!(empty.code, 0);
    assert!(empty.results.contains("No removal"), "{}", empty.results);

    home.create_project("first");
    home.run(&["purge", "--apply"]);
    home.create_project("second");
    home.run(&["purge", "--apply"]);
    home.run(&["purge"]);

    let ran = home.run(&["history"]);
    assert_eq!(ran.code, 0, "{}", ran.messages);
    let position = |text: &str| ran.results.find(text).unwrap_or_else(|| panic!("{text}"));
    assert!(position("second") < position("first"), "{}", ran.results);
    assert_eq!(ran.results.matches("purge: removed 1").count(), 2);

    let (code, document) = home.run_json(&["history"]);
    assert_eq!(code, 0);
    assert_eq!(document["command"], "history");
    let runs = document["runs"].as_array().unwrap();
    assert_eq!(runs.len(), 2);
    let item = &runs[0]["items"][0];
    assert_eq!(item["outcome"], "removed");
    assert!(item["id"].as_str().unwrap().contains("second"));
    assert!(item["project"].as_str().unwrap().ends_with("second"));
    assert_eq!(item["kind"], serde_json::Value::Null);
}

#[test]
fn history_tells_what_failed_and_why() {
    let home = MadeUpHome::new();
    let stuck = home.create_project("stuck");
    let Some(_obstacle) = Obstacle::create(&stuck) else {
        return;
    };
    home.run(&["purge", "--apply"]);
    let ran = home.run(&["history"]);
    assert!(ran.results.contains("failed 1"), "{}", ran.results);
    assert!(ran.results.contains("cannot be removed"));
}

#[test]
fn an_item_without_a_last_line_may_be_gone_and_history_says_why() {
    let home = MadeUpHome::new();
    home.create_project("app");
    home.run(&["purge", "--apply"]);
    let journal = home.locate_dirs().state.join("journal.jsonl");
    let lines = fs::read_to_string(&journal).unwrap();
    let first_line = lines.lines().next().unwrap();
    fs::write(&journal, format!("{first_line}\n")).unwrap();
    let ran = home.run(&["history"]);
    assert!(ran.results.contains("not finished 1"), "{}", ran.results);
    assert!(ran.results.contains("could not write"), "{}", ran.results);
    assert!(ran.results.contains("part or all of it may be gone"));
}

#[test]
fn history_says_what_went_to_the_trash_and_frees_nothing_for_it() {
    let home = MadeUpHome::new();
    home.create_project("app");
    home.run(&["purge", "--apply"]);
    let journal = home.locate_dirs().state.join("journal.jsonl");
    let lines = fs::read_to_string(&journal).unwrap();
    let begin = lines.lines().next().unwrap();
    let end = begin.replace("\"phase\":\"begin\"", "\"phase\":\"end\"");
    let end = end.strip_suffix('}').unwrap();
    let end = format!("{end},\"outcome\":\"trashed\",\"bytes\":0}}");
    fs::write(&journal, format!("{begin}\n{end}\n")).unwrap();
    let ran = home.run(&["history"]);
    let expected = "purge: removed nothing, trashed 1";
    assert!(ran.results.contains(expected), "{}", ran.results);
    assert!(ran.results.contains("  in the Trash\n"), "{}", ran.results);
    let (_, document) = home.run_json(&["history"]);
    let item = &document["runs"][0]["items"][0];
    assert_eq!(item["outcome"], "trashed");
    assert_eq!(item["reason"], serde_json::Value::Null);
    assert_eq!(item["bytes"], 0);
}
