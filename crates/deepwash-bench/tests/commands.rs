use std::fs;
use std::path::Path;

use assert_cmd::{Command, cargo::cargo_bin_cmd};
use predicates::prelude::PredicateBooleanExt;
use predicates::str::contains;
use tempfile::TempDir;

fn bench() -> Command {
    cargo_bin_cmd!("deepwash-bench")
}

#[test]
fn measure_and_explore_print_totals_and_no_name_found_inside() {
    let sandbox = TempDir::new().unwrap();
    let folder = sandbox.path().join("private-folder");
    fs::create_dir(&folder).unwrap();
    fs::write(folder.join("private-file"), "private").unwrap();
    for command in ["measure", "explore"] {
        bench()
            .args([command, "--threads", "2", "--runs", "3"])
            .arg(sandbox.path())
            .assert()
            .success()
            .stdout(contains("entries: 2").and(contains("threads: 2")))
            .stdout(contains("median of 3 runs").and(contains("peak memory")))
            .stdout(contains("private").not());
    }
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

#[test]
fn listing_prints_each_portable_figure_with_its_unit() {
    let temporary_folder = TempDir::new().unwrap();
    let assert = bench()
        .env("TMPDIR", temporary_folder.path())
        .env("TMP", temporary_folder.path())
        .env("TEMP", temporary_folder.path())
        .args(["listing", "--files", "200"])
        .assert()
        .success();
    let output = String::from_utf8_lossy(&assert.get_output().stdout).into_owned();
    for label in [
        "listing by deepwash",
        "read_dir and symlink_metadata",
        "names only",
    ] {
        let lines: Vec<&str> = output
            .lines()
            .filter(|line| line.starts_with(label))
            .collect();
        assert_eq!(lines.len(), 2, "{label} in {output}");
        assert!(lines.iter().all(|line| line.ends_with(" ms")), "{output}");
    }
    assert!(
        output.contains("figures are medians of 5 runs\n"),
        "{output}"
    );
    assert!(output.contains("wide folder: 20000 files\n"), "{output}");
    let left_behind = fs::read_dir(temporary_folder.path()).unwrap().count();
    assert_eq!(left_behind, 0);
    assert_eq!(
        output.contains("measured on macOS only"),
        !cfg!(target_os = "macos"),
        "{output}"
    );
}

#[test]
fn generate_writes_the_caches_and_small_files_in_the_truth() {
    let sandbox = TempDir::new().unwrap();
    bench()
        .args(["generate", "--files", "200", "--seed", "1"])
        .args(["--small-files", "3"])
        .arg(sandbox.path().join("home"))
        .assert()
        .success();
    let truth = fs::read_to_string(sandbox.path().join("truth.json")).unwrap();
    assert!(
        truth.contains(".cache/mesa_shader_cache") && truth.contains("cache_traps"),
        "{truth}"
    );
    assert!(
        sandbox
            .path()
            .join("home/.cache/mesa_shader_cache")
            .is_dir()
    );
    unlock_for_removal(&sandbox.path().join("home/Documents/private"));
}

#[cfg(unix)]
fn unlock_for_removal(folder: &Path) {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(folder, fs::Permissions::from_mode(0o700)).unwrap();
}

#[cfg(not(unix))]
fn unlock_for_removal(_folder: &Path) {}
