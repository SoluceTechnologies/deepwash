use std::fs;
use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};

use tempfile::TempDir;

use crate::platform::{RunningPrograms, resolve_path};
use crate::safety::tests::fixtures::report_not_run;

fn find_program_that_mounts(source: &str, wanted: [&str; 4], expected: [bool; 4]) {
    let sandbox = TempDir::new().unwrap();
    let sandbox = resolve_path(sandbox.path()).unwrap();
    fs::create_dir_all(sandbox.join("project/source/deep")).unwrap();
    fs::create_dir(sandbox.join("other")).unwrap();
    let steps = "mount --bind \"$1\" /mnt && cd /mnt && echo ready && exec cat";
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
        .arg(sandbox.join(source))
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
    let found = wanted.map(|folder| programs.find_inside(&sandbox.join(folder)).is_some());
    assert_eq!(found, expected, "{source}");
}

#[test]
fn a_program_that_sees_the_project_or_a_part_of_it_under_another_name_is_found() {
    let wanted = ["project", "project/source", "project/source/deep", "other"];
    find_program_that_mounts("project", wanted, [true, false, false, false]);
    find_program_that_mounts("project/source", wanted, [true, true, false, false]);
    find_program_that_mounts("other", wanted, [false, false, false, true]);
}
