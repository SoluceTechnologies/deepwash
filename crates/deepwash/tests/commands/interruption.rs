use std::io::{BufRead, BufReader, Read, Result};
use std::path::PathBuf;
use std::process::{Child, ChildStderr, ChildStdout, Command, Stdio};

use crate::support::{MadeUpHome, is_there};

const PROJECTS: usize = 500;
const CANCELLED: i32 = 130;

struct BlockedRun {
    home: MadeUpHome,
    targets: Vec<PathBuf>,
    program: Child,
    results: BufReader<ChildStdout>,
    messages: BufReader<ChildStderr>,
}

#[allow(
    clippy::disallowed_methods,
    reason = "the test starts the program and sends signals to it"
)]
impl BlockedRun {
    fn start() -> Self {
        let home = MadeUpHome::new();
        let long_name = "x".repeat(200);
        let targets = (0..PROJECTS)
            .map(|index| home.create_project(format!("{index}-{long_name}")))
            .collect();
        let mut program = Command::new(env!("CARGO_BIN_EXE_deepwash"))
            .args(["purge", "--apply"])
            .envs(home.list_variables())
            .env_remove("SUDO_UID")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut results = BufReader::with_capacity(1, program.stdout.take().unwrap());
        let messages = BufReader::new(program.stderr.take().unwrap());
        results.read_line(&mut String::new()).unwrap();
        Self {
            home,
            targets,
            program,
            results,
            messages,
        }
    }

    fn interrupt(&mut self, expected_message: &str) {
        let status = Command::new("kill")
            .args(["-INT", &self.program.id().to_string()])
            .status();
        assert!(status.unwrap().success());
        let mut lines = self.messages.by_ref().lines().map(Result::unwrap);
        assert!(lines.any(|line| line.contains(expected_message)));
    }

    fn assert_everything_is_there(&self) {
        assert!(self.targets.iter().all(|target| is_there(target)));
        let history = self.home.run(&["history"]);
        assert!(history.results.contains("No removal"));
    }
}

#[test]
fn an_interruption_stops_before_the_next_item() {
    let mut run = BlockedRun::start();
    run.interrupt("Press Ctrl-C again");
    let mut results = String::new();
    run.results.read_to_string(&mut results).unwrap();
    assert_eq!(run.program.wait().unwrap().code(), Some(CANCELLED));
    assert!(results.contains("Removed 0 items"));
    assert!(!results.contains("\nskipped"));
    run.assert_everything_is_there();
}

#[test]
fn a_second_interruption_leaves_at_once() {
    let mut run = BlockedRun::start();
    run.interrupt("Press Ctrl-C again");
    run.interrupt("Stopped at once");
    assert_eq!(run.program.wait().unwrap().code(), Some(CANCELLED));
    run.assert_everything_is_there();
}
