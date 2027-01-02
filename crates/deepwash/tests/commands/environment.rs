use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use deepwash_fake_engine::Stock;
use serde_json::Value;

use crate::support::{MadeUpHome, SANDBOX, VARIABLES_THAT_A_PROGRAM_NEEDS, create_file, is_there};

const STARTS_OF_A_PROGRAM: [&str; 2] =
    [concat!("Command", "::new("), concat!("cargo_bin", "_cmd!(")];
const WAYS_TO_ISOLATE: [&str; 2] = ["isolate(", "isolate_for_an_engine("];
const PROGRAMS_THAT_REACH_NO_CACHE: [&str; 5] = [
    "\"kill\"",
    "\"ps\"",
    "\"tar\"",
    "\"sha256sum\"",
    "folder.path().join(\"program\")",
];
const RUNS_ON_THROWAWAY_MACHINES_ONLY: &str = "owner_tools_real";

fn find_programs_that_are_not_isolated(source: &str) -> Vec<&str> {
    let starts = STARTS_OF_A_PROGRAM.iter();
    let starts = starts.flat_map(|start| source.match_indices(start));
    let open = starts.filter(|(place, start)| {
        let before = source[..*place].trim_end();
        let before = before.strip_suffix("process::").unwrap_or(before);
        let program = &source[place + start.len()..];
        let mut harmless = PROGRAMS_THAT_REACH_NO_CACHE.iter();
        !WAYS_TO_ISOLATE.iter().any(|way| before.ends_with(way))
            && !harmless.any(|name| program.starts_with(name))
    });
    let lines = open.map(|(place, _)| source[place..].lines().next().unwrap_or_default());
    lines.collect()
}

fn list_sources(folder: &Path) -> Vec<PathBuf> {
    let entries = fs::read_dir(folder).unwrap();
    let paths = entries.map(|entry| entry.unwrap().path());
    let paths = paths.filter(|path| !path.ends_with(RUNS_ON_THROWAWAY_MACHINES_ONLY));
    paths
        .flat_map(|path| {
            if path.is_dir() {
                list_sources(&path)
            } else {
                vec![path]
            }
        })
        .collect()
}

#[test]
fn every_test_that_starts_a_program_gives_it_an_empty_environment_first() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let sources = list_sources(&folder);
    assert!(sources.len() > 50, "{sources:?}");
    for source in sources {
        let text = fs::read_to_string(&source).unwrap();
        let found = find_programs_that_are_not_isolated(&text);
        assert!(
            found.is_empty(),
            "{} starts a program without 'isolate', so a variable of the developer could lead it \
             to a real cache or engine: {found:?}",
            source.display()
        );
    }
}

#[test]
fn one_isolated_program_does_not_excuse_another() {
    let start = STARTS_OF_A_PROGRAM[0];
    let with = format!("fn a() {{\n    home.isolate(\n        {start}\"x\"));\n}}\n");
    let without = format!("fn b() {{\n    {start}\"y\").spawn();\n}}\n");
    let count = |text: &str| find_programs_that_are_not_isolated(text).len();
    assert_eq!(count(&with), 0);
    for text in [
        format!("{with}{without}"),
        format!("{without}{with}"),
        format!("{start}\"y\").envs(home.list_variables());"),
    ] {
        assert_eq!(count(&text), 1, "{text}");
    }
}

#[test]
#[allow(
    clippy::disallowed_methods,
    reason = "the test asks a program of the system which variables it was given"
)]
fn a_program_gets_no_variable_that_is_not_in_a_list() {
    let home = MadeUpHome::new();
    let given = home.list_variables().map(|(name, _)| name);
    let allowed = given.into_iter().chain(VARIABLES_THAT_A_PROGRAM_NEEDS);
    let allowed: BTreeSet<String> = allowed.map(str::to_uppercase).collect();
    let mut program = if cfg!(windows) {
        home.isolate(Command::new("cmd"))
    } else {
        home.isolate(Command::new("env"))
    };
    if cfg!(windows) {
        program.args(["/c", "set"]);
    }
    let output = program.output().unwrap();
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    let names = text.lines().filter_map(|line| line.split_once('='));
    let names: BTreeSet<String> = names.map(|(name, _)| name.to_uppercase()).collect();
    assert!(names.contains("HOME") && names.contains(SANDBOX), "{text}");
    let set_by_the_system = [
        "__CF_USER_TEXT_ENCODING",
        "PROCESSOR_ARCHITECTURE",
        "PROMPT",
    ]
    .map(String::from);
    let unknown = names.difference(&allowed);
    let unknown: Vec<_> = unknown
        .filter(|name| !set_by_the_system.contains(name))
        .collect();
    assert!(unknown.is_empty(), "{unknown:?}");
}

#[test]
fn a_cache_outside_the_sandbox_stays_when_everything_is_selected_and_confirmed() {
    let (home, developer) = (MadeUpHome::new(), MadeUpHome::new());
    let cache = home.create_cache();
    let real = developer.sandbox.join("npm").join("_cacache");
    create_file(&real.join("entry"), 30, 10);
    let with_a_leak = |arguments: &[&str]| {
        let mut command = home.command();
        command.env("npm_config_cache", developer.sandbox.join("npm"));
        command.args(arguments).output().unwrap()
    };
    let id = real.to_str().unwrap();
    with_a_leak(&["clean", "--apply", "--yes", "--select", id]);
    assert!(is_there(&real.join("entry")) && !is_there(&cache));
}

#[test]
fn the_made_up_environment_reaches_no_engine_in_a_usual_place() {
    let home = MadeUpHome::new();
    for arguments in [&["docker"][..], &["docker", "--context", "default"]] {
        let mut command = home.command();
        command.env("DOCKER_HOST", "").args(arguments);
        let output = command.output().unwrap();
        let messages = String::from_utf8(output.stderr).unwrap();
        assert_eq!(output.status.code(), Some(4), "{messages}");
        assert!(!messages.contains("docker.sock"), "{messages}");
        assert!(!messages.contains("docker_engine"), "{messages}");
    }
}

#[test]
fn the_sandbox_refuses_the_objects_of_an_engine_so_their_tests_run_without_it() {
    let (home, engine) = (MadeUpHome::new(), Stock::usual().serve());
    let cache = home.create_cache();
    let docker = ["docker", "--host", &engine.host, "--apply", "--yes"];
    assert_eq!(home.run(&docker).code, 3);
    assert_eq!(engine.list_changes(), [""; 0]);
    let mut command = home.command_for_an_engine();
    let output = command.args(["clean", "--json"]).output().unwrap();
    let document: Value = serde_json::from_slice(&output.stdout).unwrap();
    let paths = document["items"].as_array().unwrap().iter();
    let paths: Vec<&str> = paths.map(|item| item["path"].as_str().unwrap()).collect();
    assert_eq!(paths.len(), 1, "{document}");
    let reached = fs::canonicalize(paths[0]).unwrap();
    assert_eq!(reached, fs::canonicalize(cache).unwrap());
}

#[test]
fn the_applications_of_this_computer_are_in_no_list_of_a_test() {
    let home = MadeUpHome::new();
    let (code, document) = home.run_json(&["uninstall"]);
    assert_eq!(code, 0, "{document:#}");
    for list in ["items", "skipped"] {
        assert!(
            document[list].as_array().unwrap().is_empty(),
            "{document:#}"
        );
    }
    assert_eq!(document["command"], "uninstall");
    assert_eq!(home.run(&["uninstall", "draw", "--apply", "--yes"]).code, 2);
}
