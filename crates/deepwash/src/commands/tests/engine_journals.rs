use std::fs;
use std::path::PathBuf;
use std::thread;
use std::time::Duration;

use deepwash_core::platform::Dirs;
use deepwash_fake_engine::{Reply, STOPPED};
use serde_json::json;

use super::fixtures::find_made_up_home_for_engines;
use super::two_engines::TwoEngines;
use crate::exit::Exit;

#[test]
fn a_journal_that_fails_in_one_engine_stops_before_the_next() {
    let name = "commands::tests::engine_journals::a_journal_that_fails_in_one_engine_stops_before_the_next";
    if find_made_up_home_for_engines(name).is_none() {
        return;
    }
    let engines = TwoEngines::start();
    let route = format!("DELETE /containers/{STOPPED}");
    let removed = Reply::Late(Duration::from_secs(1), Box::new(Reply::Nothing(204)));
    engines.first.reply(&route, removed);
    let stopped = thread::scope(|scope| {
        scope.spawn(|| {
            engines.wait_for_changes([1, 0]);
            break_the_journal();
        });
        engines.talk(&["--apply"], Some("y")).unwrap()
    });
    assert_eq!(stopped.exit, Exit::SomeFailed, "{}", stopped.results);
    assert_eq!(engines.count_changes(), [1, 0]);
    let never_started = stopped.results.matches("it was not started, because");
    assert_eq!(never_started.count(), 5, "{}", stopped.results);
}

#[test]
fn a_journal_turned_off_in_one_engine_stays_off_for_the_next() {
    let name = "commands::tests::engine_journals::a_journal_turned_off_in_one_engine_stays_off_for_the_next";
    if find_made_up_home_for_engines(name).is_none() {
        return;
    }
    let engines = TwoEngines::start();
    let accept = || {
        break_the_journal();
        Ok("y".into())
    };
    let removed = Reply::Json(200, json!({ "SpaceReclaimed": 0 }));
    let removed = Reply::Late(Duration::from_secs(1), Box::new(removed));
    engines.first.reply("POST /build/prune", removed);
    let arguments = ["--apply", "--no-journal"];
    let applied = thread::scope(|scope| {
        scope.spawn(|| {
            engines.wait_for_changes([3, 0]);
            fs::remove_dir(locate_journal()).unwrap();
        });
        engines.talk_with(&arguments, Some(&accept)).unwrap()
    });
    assert!(!locate_journal().exists());
    assert_eq!(applied.exit, Exit::Success, "{}", applied.results);
    assert_eq!(engines.count_changes(), [3, 3]);
    let warnings = applied
        .messages
        .matches("history of this run is incomplete");
    assert_eq!(warnings.count(), 1, "{}", applied.messages);
}

fn locate_journal() -> PathBuf {
    Dirs::from_env().unwrap().state.join("journal.jsonl")
}

fn break_the_journal() {
    fs::remove_file(locate_journal()).unwrap();
    fs::create_dir(locate_journal()).unwrap();
}
