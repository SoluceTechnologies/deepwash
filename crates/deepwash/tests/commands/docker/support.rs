use assert_cmd::Command;
use deepwash_fake_engine::FakeEngine;
use serde_json::Value;

use crate::support::{MadeUpHome, Ran};

pub fn command(home: &MadeUpHome, engine: &FakeEngine, arguments: &[&str]) -> Command {
    let mut command = home.command();
    command
        .env_remove("DEEPWASH_SANDBOX")
        .args(["docker", "--host", &engine.host])
        .args(arguments);
    command
}

pub fn run(home: &MadeUpHome, engine: &FakeEngine, arguments: &[&str]) -> Ran {
    let output = command(home, engine, arguments).output().unwrap();
    Ran {
        code: output.status.code().unwrap(),
        results: String::from_utf8(output.stdout).unwrap(),
        messages: String::from_utf8(output.stderr).unwrap(),
    }
}

pub fn run_json(home: &MadeUpHome, engine: &FakeEngine, arguments: &[&str]) -> (i32, Value) {
    let arguments = [arguments, &["--json"]].concat();
    let ran = run(home, engine, &arguments);
    let document = serde_json::from_str(&ran.results);
    (ran.code, document.unwrap_or_else(|_| panic!("{ran:?}")))
}

pub fn list_changes(engine: &FakeEngine) -> Vec<String> {
    let without_version = |change: String| change.replacen("/v1.57", "", 1);
    let without_question = |change: String| match change.split_once('?') {
        Some((change, _)) => change.to_string(),
        None => change,
    };
    let changes = engine.list_changes().into_iter().map(without_version);
    changes.map(without_question).collect()
}

pub fn list_ticked(document: &Value) -> Vec<&str> {
    let items = document["items"].as_array().unwrap().iter();
    let ticked = items.filter(|item| item["ticked"] == true);
    ticked.map(|item| item["name"].as_str().unwrap()).collect()
}

pub fn find_item<'document>(document: &'document Value, name: &str) -> &'document Value {
    let items = document["items"].as_array().unwrap().iter();
    let skipped = document["skipped"].as_array().unwrap().iter();
    let mut found = items.chain(skipped).filter(|item| item["name"] == name);
    found
        .next()
        .unwrap_or_else(|| panic!("{name} is not in {document}"))
}
