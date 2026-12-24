use std::fs;
use std::path::PathBuf;
use std::thread;
use std::time::Duration;

use clap::Parser;
use deepwash_core::model::CancelToken;
use deepwash_core::platform::Dirs;
use deepwash_core::providers::docker::{DockerEnv, Endpoint, EndpointRequest, resolve};
use deepwash_fake_engine::{FakeEngine, Reply, STOPPED, Stock};
use serde_json::{Value, json};

use super::fixtures::{Conversation, Streams, find_made_up_home_for_engines, open_console};
use crate::cli::{Cli, Command};
use crate::commands::docker::clean_engines;
use crate::commands::history::show_history;
use crate::console::AnswerReader;
use crate::exit::{Exit, Failure};

struct TwoEngines {
    first: FakeEngine,
    second: FakeEngine,
}

impl TwoEngines {
    fn start() -> Self {
        let start = |identifier: &str| {
            let engine = Stock::usual().serve();
            engine.answer("/info", json!({ "ID": identifier }));
            engine
        };
        Self {
            first: start("one"),
            second: start("two"),
        }
    }

    fn list_endpoints(&self) -> Vec<Endpoint> {
        let named = [("default", &self.first), ("other", &self.second)];
        named
            .map(|(name, engine)| {
                let request = EndpointRequest {
                    host: Some(engine.host.clone()),
                    context: None,
                };
                let mut found = resolve(&request, &DockerEnv::from_env()).unwrap();
                let mut endpoint = found.remove(0);
                endpoint.name = name.into();
                endpoint
            })
            .into()
    }

    fn talk(&self, arguments: &[&str], answer: Option<&str>) -> Result<Conversation, Failure> {
        let read_answer = || Ok(answer.unwrap_or_default().to_string());
        self.talk_with(arguments, answer.is_some().then_some(&read_answer as _))
    }

    fn talk_with(
        &self,
        arguments: &[&str],
        read_answer: Option<AnswerReader>,
    ) -> Result<Conversation, Failure> {
        let cli = Cli::parse_from(["deepwash", "docker"].iter().chain(arguments));
        let Some(Command::Docker(options)) = &cli.command else {
            panic!("these tests only run 'docker'");
        };
        let (mut results, mut messages) = (Vec::new(), Vec::new());
        let streams = Streams {
            results: &mut results,
            messages: &mut messages,
            are_results_on_screen: true,
        };
        let mut console = open_console(streams, cli.global.json, read_answer);
        let endpoints = self.list_endpoints();
        let cancel = CancelToken::new();
        let exit = clean_engines(endpoints, options, &cli.global, &cancel, &mut console)?;
        Ok(Conversation {
            exit,
            results: String::from_utf8(results).unwrap(),
            messages: String::from_utf8(messages).unwrap(),
        })
    }

    fn count_changes(&self) -> [usize; 2] {
        [&self.first, &self.second].map(|engine| engine.list_changes().len())
    }
}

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
    let question = "Remove 6 items";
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
fn a_journal_that_fails_in_one_engine_stops_before_the_next() {
    let name = "commands::tests::engines::a_journal_that_fails_in_one_engine_stops_before_the_next";
    if find_made_up_home_for_engines(name).is_none() {
        return;
    }
    let engines = TwoEngines::start();
    let route = format!("DELETE /containers/{STOPPED}");
    let removed = Reply::Late(Duration::from_secs(1), Box::new(Reply::Nothing(204)));
    engines.first.reply(&route, removed);
    let stopped = thread::scope(|scope| {
        scope.spawn(|| {
            while engines.count_changes() == [0, 0] {
                thread::sleep(Duration::from_millis(5));
            }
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
    let name =
        "commands::tests::engines::a_journal_turned_off_in_one_engine_stays_off_for_the_next";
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
            while engines.count_changes() != [3, 0] {
                thread::sleep(Duration::from_millis(5));
            }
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
    engines.second.answer("/info", json!({ "ID": "one" }));
    let shown = engines.talk(&[], None).unwrap().results;
    assert_eq!(shown.matches("Docker engine").count(), 1, "{shown}");
}
