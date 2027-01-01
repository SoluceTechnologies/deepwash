use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::support::{MadeUpHome, is_there};

const FIELDS: [&str; 13] = [
    "at",
    "health",
    "uptime",
    "processor",
    "memory",
    "disks",
    "network",
    "graphics",
    "temperatures",
    "fans",
    "battery",
    "programs",
    "missing",
];

#[allow(
    clippy::disallowed_methods,
    reason = "the test starts the program, reads what it writes and interrupts it"
)]
fn watch(home: &MadeUpHome, arguments: &[&str]) -> Child {
    Command::new(env!("CARGO_BIN_EXE_deepwash"))
        .args(["status", "--watch"])
        .args(arguments)
        .envs(home.list_variables())
        .env_remove("SUDO_UID")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap()
}

fn assert_is_whole(document: &Value) {
    assert_eq!(document["schema_version"], 1);
    assert_eq!(document["command"], "status");
    for field in FIELDS {
        assert!(document.get(field).is_some(), "{field} in {document}");
    }
    for absent in ["dry_run", "complete"] {
        assert!(document.get(absent).is_none(), "{absent}");
    }
    assert!(document["health"]["score"].as_u64().unwrap() <= 100);
    for field in ["reasons", "not_checked"] {
        assert!(document["health"][field].is_array());
    }
    for missing in document["missing"].as_array().unwrap() {
        assert!(missing["is_failure"].is_boolean());
        assert!(!missing["why"].as_str().unwrap().is_empty());
    }
}

#[test]
fn one_answer_takes_two_samples_so_it_holds_rates() {
    let home = MadeUpHome::new();
    let started = Instant::now();
    let (code, document) = home.run_json(&["status"]);
    assert_eq!(code, 0);
    assert!(started.elapsed() >= Duration::from_secs(1));
    assert_is_whole(&document);
    assert!(document["processor"]["percent"].is_number(), "{document}");
    let missing = document["missing"].as_array().unwrap();
    assert!(missing.iter().all(|missing| missing["part"] != "rates"));
    let disks = document["disks"].as_array().unwrap();
    assert!(disks.iter().all(|disk| disk["smart_state"] == Value::Null));
    let dirs = home.locate_dirs();
    assert!(!is_there(&dirs.state) && !is_there(&dirs.cache));
}

#[test]
fn the_text_names_the_score_and_the_programs() {
    let ran = MadeUpHome::new().run(&["status"]);
    assert_eq!(ran.code, 0, "{}", ran.messages);
    for expected in ["Health ", " of 100", "Processor", "Memory", "Programs"] {
        assert!(
            ran.results.contains(expected),
            "{expected}: {}",
            ran.results
        );
    }
}

#[test]
fn watch_writes_one_document_on_each_line() {
    let home = MadeUpHome::new();
    let mut program = watch(&home, &["--json"]);
    let lines = BufReader::new(program.stdout.take().unwrap()).lines();
    let documents = lines.take(2).map(|line| {
        let document: Value = serde_json::from_str(&line.unwrap()).unwrap();
        assert_is_whole(&document);
        document["at"].as_i64().unwrap()
    });
    let moments: Vec<i64> = documents.collect();
    assert!(moments[0] < moments[1], "{moments:?}");
    assert_eq!(program.wait().unwrap().code(), Some(0));
}

#[test]
fn a_closed_pipe_ends_watch_with_0() {
    for arguments in [&["--json"][..], &[]] {
        let mut program = watch(&MadeUpHome::new(), arguments);
        drop(program.stdout.take());
        let output = program.wait_with_output().unwrap();
        assert_eq!(output.status.code(), Some(0));
        assert!(output.stderr.is_empty(), "{output:?}");
    }
}

#[cfg(unix)]
#[test]
#[allow(
    clippy::disallowed_methods,
    reason = "the test interrupts the program that it started"
)]
fn ctrl_c_ends_watch_with_130() {
    for interval in ["1", "3600"] {
        let mut program = watch(&MadeUpHome::new(), &["--json", "--interval", interval]);
        let mut lines = BufReader::new(program.stdout.take().unwrap()).lines();
        lines.next().unwrap().unwrap();
        let number = program.id().to_string();
        let sent = Command::new("kill").args(["-INT", &number]).status();
        assert!(sent.unwrap().success());
        let started = Instant::now();
        assert_eq!(program.wait().unwrap().code(), Some(130));
        assert!(started.elapsed() < Duration::from_secs(5));
        let rest: Vec<String> = lines.map(Result::unwrap).collect();
        let is_document = |line: &String| serde_json::from_str::<Value>(line).is_ok();
        assert!(rest.iter().all(is_document), "{rest:?}");
    }
}

#[test]
fn status_refuses_apply() {
    let home = MadeUpHome::new();
    for option in ["--apply", "--yes", "--dry-run", "--no-journal"] {
        let ran = home.run(&["status", option]);
        assert_eq!(ran.code, 2, "{option}");
        assert!(ran.messages.contains(option), "{}", ran.messages);
    }
    for interval in ["0", "3601", "-1", "soon"] {
        let ran = home.run(&["status", "--interval", interval]);
        assert_eq!(ran.code, 2, "{interval}");
    }
    let misplaced = home.run(&["--interval", "2", "status"]);
    assert_eq!(misplaced.code, 2);
    let advice = "deepwash status --interval";
    assert!(
        misplaced.messages.contains(advice),
        "{}",
        misplaced.messages
    );
}
