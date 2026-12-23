use std::fs;
use std::path::{Path, PathBuf};

use super::fixtures::{TemporaryHome, choose_home, describe_folder, plan_protection};
use crate::safety::Refusal;
use crate::safety::spelling::check_spelling;
use crate::safety::system::System;

const HOSTILE_PATHS: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/hostile_paths.txt"
));

struct HostilePath {
    systems: Vec<System>,
    reason: &'static str,
    path: &'static str,
}

fn read_hostile_paths() -> Vec<HostilePath> {
    HOSTILE_PATHS
        .lines()
        .map(|line| {
            let mut columns = line.splitn(3, '|').map(str::trim);
            HostilePath {
                systems: match columns.next().unwrap() {
                    "any" => vec![System::Linux, System::MacOs, System::Windows],
                    "unix" => vec![System::Linux, System::MacOs],
                    "linux" => vec![System::Linux],
                    "macos" => vec![System::MacOs],
                    "windows" => vec![System::Windows],
                    unknown => panic!("unknown system {unknown}"),
                },
                reason: columns.next().unwrap(),
                path: columns.next().unwrap(),
            }
        })
        .collect()
}

fn fill_in(path: &str, home: &str) -> String {
    let path = match path.strip_prefix('~') {
        Some(rest) if !rest.starts_with('{') => format!("{home}{rest}"),
        _ => path.to_string(),
    };
    [
        ("{empty}", ""),
        ("{slash}", "/"),
        ("{space}", " "),
        ("{newline}", "\n"),
        ("{escape}", "\u{1b}"),
        ("{delete}", "\u{7f}"),
        ("{next-line}", "\u{85}"),
    ]
    .iter()
    .fold(path, |path, (token, text)| path.replace(token, text))
}

fn name_reason(refusal: &Refusal) -> &'static str {
    match refusal {
        Refusal::NotAbsolute { .. } => "not-absolute",
        Refusal::Traversal { .. } => "traversal",
        Refusal::ControlCharacter { .. } => "control",
        Refusal::AmbiguousName { .. } => "ambiguous",
        Refusal::OtherShare { .. } => "share",
        Refusal::Protected { .. } => "protected",
        _ => "something else",
    }
}

#[test]
fn every_hostile_path_is_refused() {
    let hostile_paths = read_hostile_paths();
    assert!(hostile_paths.len() >= 60);
    for hostile in hostile_paths {
        for system in hostile.systems {
            let home = choose_home(system);
            let text = fill_in(hostile.path, home);
            let path = Path::new(&text);
            let refusal = check_spelling(system, path)
                .and_then(|()| plan_protection(system, home).check_path(path))
                .expect_err(&format!("{system:?} {text:?} must be refused"));
            assert_eq!(
                name_reason(&refusal),
                hostile.reason,
                "{system:?} {text:?}: {refusal}"
            );
        }
    }
}

#[test]
fn hostile_paths_that_exist_in_the_home_are_refused_by_the_gate() {
    let mut checked_paths = 0;
    for hostile in read_hostile_paths() {
        let is_inside_home = hostile.path.starts_with("~/") || hostile.path.starts_with(r"~\");
        let runs_here = hostile.systems.contains(&System::CURRENT);
        if !is_inside_home || !runs_here || hostile.reason != "protected" {
            continue;
        }
        let home = TemporaryHome::new();
        let own_folder_name = if cfg!(windows) {
            r"\deepwash"
        } else {
            "/deepwash"
        };
        if hostile.path.contains(own_folder_name) {
            continue;
        }
        let path = fill_in(hostile.path, home.dirs.home.to_str().unwrap());
        let created_folder: PathBuf = Path::new(&path).components().collect();
        if fs::create_dir_all(&created_folder).is_err() {
            continue;
        }
        let item = describe_folder(Path::new(&path), &home.dirs.home);
        let refusal = home.open_gate().check(&item).unwrap_err();
        assert_eq!(name_reason(&refusal), "protected", "{path:?}: {refusal}");
        checked_paths += 1;
    }
    assert!(checked_paths > 20);
}
