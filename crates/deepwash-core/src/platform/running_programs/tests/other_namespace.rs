use std::fs;
use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};

use tempfile::TempDir;

use crate::platform::{RunningPrograms, resolve_path};
use crate::safety::tests::fixtures::report_not_run;

#[test]
fn a_program_that_sees_the_project_under_another_name_is_found() {
    let sandbox = TempDir::new().unwrap();
    let project = resolve_path(sandbox.path()).unwrap().join("project");
    let other = resolve_path(sandbox.path()).unwrap().join("other");
    fs::create_dir_all(project.join("source")).unwrap();
    fs::create_dir(&other).unwrap();
    let steps = "mount --bind \"$1\" /mnt && cd /mnt/source && echo ready && exec cat";
    let program = Command::new("unshare")
        .args([
            "--user",
            "--map-root-user",
            "--mount",
            "sh",
            "-c",
            steps,
            "sh",
        ])
        .arg(&project)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn();
    let Ok(mut program) = program else {
        return report_not_run("this system has no program that starts a namespace");
    };
    let mut line = String::new();
    BufReader::new(program.stdout.as_mut().unwrap())
        .read_line(&mut line)
        .unwrap();
    let programs = RunningPrograms::read().unwrap();
    program.kill().unwrap();
    program.wait().unwrap();
    if line.is_empty() {
        return report_not_run("this system does not let a user namespace mount a folder");
    }
    assert!(programs.find_inside(&project).is_some());
    assert!(programs.find_inside(&project.join("source")).is_some());
    assert_eq!(programs.find_inside(&other), None);
}
