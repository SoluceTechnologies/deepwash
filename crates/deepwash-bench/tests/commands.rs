use std::fs;

use assert_cmd::{Command, cargo::cargo_bin_cmd};
use predicates::prelude::PredicateBooleanExt;
use predicates::str::contains;
use tempfile::TempDir;

fn bench() -> Command {
    cargo_bin_cmd!("deepwash-bench")
}

#[test]
fn measure_prints_totals_and_no_name_found_inside() {
    let sandbox = TempDir::new().unwrap();
    let folder = sandbox.path().join("private-folder");
    fs::create_dir(&folder).unwrap();
    fs::write(folder.join("private-file"), "private").unwrap();
    bench()
        .args(["measure", "--threads", "2", "--runs", "3"])
        .arg(sandbox.path())
        .assert()
        .success()
        .stdout(contains("entries: 2").and(contains("threads: 2")))
        .stdout(contains("median of 3 runs").and(contains("peak memory")))
        .stdout(contains("private").not());
}

#[test]
fn measure_fails_when_the_path_is_missing() {
    let sandbox = TempDir::new().unwrap();
    bench()
        .arg("measure")
        .arg(sandbox.path().join("missing"))
        .assert()
        .failure();
}

#[test]
fn speedup_refuses_a_tree_that_is_too_small() {
    bench()
        .args(["speedup", "--files", "1"])
        .assert()
        .failure()
        .stderr(contains("files must be at least"));
}
