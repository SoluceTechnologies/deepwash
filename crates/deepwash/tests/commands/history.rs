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
