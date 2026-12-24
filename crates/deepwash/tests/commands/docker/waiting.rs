use std::io::{BufRead, BufReader, Read};
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use deepwash_fake_engine::{FakeEngine, Reply, STOPPED, Stock};
use serde_json::{Value, json};

use super::support::{list_changes, run};
use crate::support::MadeUpHome;

const LONGER_THAN_PATIENCE: Duration = Duration::from_millis(2_600);

#[allow(
    clippy::disallowed_methods,
    reason = "the test starts the program and sends signals to it"
)]
fn start(home: &MadeUpHome, engine: &FakeEngine, options: &[&str]) -> Child {
    Command::new(env!("CARGO_BIN_EXE_deepwash"))
        .args(["docker", "--host", &engine.host])
        .args(options)
        .envs(home.list_variables())
        .env_remove("DEEPWASH_SANDBOX")
        .env_remove("SUDO_UID")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap()
}

#[allow(
    clippy::disallowed_methods,
    reason = "the test sends a signal to the program that it started"
)]
fn cancel_when_told(mut program: Child, awaited: &str) -> (Option<i32>, Value) {
    let messages = BufReader::new(program.stderr.take().unwrap());
    let mut lines = messages.lines().map(Result::unwrap);
    assert!(lines.any(|line| line.contains(awaited)), "{awaited}");
    let signal = Command::new("kill")
        .args(["-INT", &program.id().to_string()])
        .status();
    assert!(signal.unwrap().success());
    let mut results = String::new();
    let mut output = program.stdout.take().unwrap();
    output.read_to_string(&mut results).unwrap();
    let code = program.wait().unwrap().code();
    (code, serde_json::from_str(&results).unwrap())
}

#[test]
fn a_slow_scan_says_what_it_waits_for_and_can_be_cancelled() {
    let (home, engine) = (MadeUpHome::new(), Stock::usual().serve());
    engine.reply("/system/df", Reply::Never);
    let (code, document) = cancel_when_told(
        start(&home, &engine, &["--json"]),
        "Waiting for the Docker engine",
    );
    assert_eq!(code, Some(130), "{document}");
    assert_eq!(document["cancelled"], true);
    assert_eq!(document["items"].as_array().unwrap().len(), 0);
}

#[test]
fn a_cancel_during_a_removal_finishes_the_object_and_leaves_the_others() {
    let (home, engine) = (MadeUpHome::new(), Stock::usual().serve());
    let removed = Reply::Late(2 * LONGER_THAN_PATIENCE, Box::new(Reply::Nothing(204)));
    engine.reply(&format!("DELETE /containers/{STOPPED}"), removed);
    let options = ["--apply", "--yes", "--json"];
    let (code, document) = cancel_when_told(start(&home, &engine, &options), "still removing");
    assert_eq!(code, Some(130), "{document}");
    assert_eq!(document["cancelled"], true);
    assert_eq!(document["totals"]["removal"]["removed"], 1, "{document}");
    assert_eq!(list_changes(&engine).len(), 1);
}

#[test]
fn the_question_about_the_uses_is_announced_when_it_takes_long() {
    let (home, engine) = (MadeUpHome::new(), Stock::usual().serve());
    let networks = json!([]);
    engine.answer_once("/networks", networks.clone());
    let late = Reply::Late(LONGER_THAN_PATIENCE, Box::new(Reply::Json(200, networks)));
    engine.reply("/networks", late);
    let ran = run(&home, &engine, &["--apply", "--yes"]);
    assert_eq!(ran.code, 0, "{} {}", ran.results, ran.messages);
    let expected = "asking again what the containers use";
    assert!(ran.messages.contains(expected), "{}", ran.messages);
}
