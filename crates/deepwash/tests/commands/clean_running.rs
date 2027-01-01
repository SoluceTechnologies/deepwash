use std::fs;
use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};

use crate::clean_document::find_entry;
use crate::support::{MadeUpHome, create_file, is_there};

struct RunningProgram(Child);

impl Drop for RunningProgram {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[allow(
    clippy::disallowed_methods,
    reason = "the test starts a program of its own, which bears the name of an application"
)]
fn start_a_program_named(home: &MadeUpHome, name: &str) -> RunningProgram {
    let program = home.sandbox.join(name);
    fs::copy("/bin/sh", &program).unwrap();
    let started = Command::new(&program)
        .args(["-c", "echo started; read line"])
        .envs(home.list_variables())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn();
    let mut started = started.unwrap();
    let mut line = String::new();
    let output = started.stdout.take().unwrap();
    BufReader::new(output).read_line(&mut line).unwrap();
    assert_eq!(line, "started\n");
    RunningProgram(started)
}

#[test]
fn the_cache_of_a_program_that_runs_stays_even_when_it_is_named() {
    let home = MadeUpHome::new();
    let other = home.create_cache();
    let cache = home.locate(&[".own", "config", "Slack", "Cache"]);
    create_file(&cache.join("entry"), 30, 10);
    let _slack = start_a_program_named(&home, "slack");
    let (_, document) = home.run_json(&["clean"]);
    let skipped = find_entry(&document["skipped"], "slack-cache");
    let reason = skipped["reason"].as_str().unwrap();
    assert!(reason.contains("slack is running. Close it, then try again"));
    assert_eq!(skipped["family"], "comms");
    let id = skipped["id"].as_str().unwrap();
    let ran = home.run(&["clean", "--apply", "--yes", "--select", id]);
    assert_eq!(ran.code, 0, "{}", ran.messages);
    let warning = format!("warning: '{id}' is not selected: slack is running. Close it");
    assert!(ran.messages.contains(&warning), "{}", ran.messages);
    assert_eq!(ran.messages.matches(id).count(), 1, "{}", ran.messages);
    assert!(is_there(&cache.join("entry")) && !is_there(&other));
}
