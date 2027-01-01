use std::ffi::OsStr;
use std::io::Write;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

use sysinfo::System;

use crate::metrics::programs::{list_programs, name_application};
use crate::safety::tests::fixtures::report_not_run;

const LONGEST_WAIT: Duration = Duration::from_secs(10);

struct StartedProgram(Child);

impl Drop for StartedProgram {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn find_name(system: &mut System, program: &StartedProgram) -> String {
    let programs = list_programs(system).into_iter();
    let mut found = programs.filter(|listed| listed.identity.0 == program.0.id());
    found.next().unwrap().application
}

fn find_file(program: &str) -> PathBuf {
    let folders = std::env::var_os("PATH").unwrap();
    let files = std::env::split_paths(&folders).map(|folder| folder.join(program));
    let mut files = files.filter_map(|file| file.canonicalize().ok());
    files.next().unwrap()
}

fn identify(file: &Path) -> (u64, u64) {
    let details = file.metadata().unwrap();
    (details.dev(), details.ino())
}

#[test]
fn a_program_that_starts_another_in_its_place_gets_the_new_name() {
    let (shell, other) = (find_file("sh"), find_file("sleep"));
    if identify(&shell) == identify(&other) {
        report_not_run("here 'sh' and 'sleep' are one and the same file");
        return;
    }
    let child = Command::new("sh")
        .args(["-c", "read line; exec sleep 60"])
        .stdin(Stdio::piped())
        .spawn();
    let mut program = StartedProgram(child.unwrap());
    let mut system = System::new();
    sleep(Duration::from_millis(200));
    let expected = name_application(Some(&other), OsStr::new("sleep"));
    assert_ne!(find_name(&mut system, &program), expected);
    let input = program.0.stdin.as_mut().unwrap();
    input.write_all(b"go\n").unwrap();
    let start = Instant::now();
    loop {
        let name = find_name(&mut system, &program);
        if name == expected {
            return;
        }
        assert!(
            start.elapsed() < LONGEST_WAIT,
            "'{name}' is not '{expected}'"
        );
        sleep(Duration::from_millis(50));
    }
}
