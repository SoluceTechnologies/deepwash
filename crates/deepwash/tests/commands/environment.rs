use std::fs;
use std::path::{Path, PathBuf};

use crate::support::{MadeUpHome, list_variables_of_caches};

const STARTS_OF_A_PROGRAM: [&str; 2] =
    [concat!("Command", "::new("), concat!("cargo_bin", "_cmd!(")];
const ENDS_OF_A_FUNCTION: [&str; 2] = ["\n}\n", "\n    }\n"];
const HARMLESS: [&str; 2] = ["\"kill\"", "\"ps\""];

fn find_programs_without_the_made_up_environment(source: &str) -> Vec<&str> {
    let starts = STARTS_OF_A_PROGRAM.iter();
    let starts = starts.flat_map(|start| source.match_indices(start));
    let rests = starts.map(|(place, start)| &source[place + start.len()..]);
    let statements = rests.map(|rest| {
        let next = STARTS_OF_A_PROGRAM.iter().chain(&ENDS_OF_A_FUNCTION);
        let ends = next.filter_map(|end| rest.find(end));
        &rest[..ends.min().unwrap_or(rest.len())]
    });
    statements
        .filter(|rest| {
            !HARMLESS.iter().any(|name| rest.starts_with(name))
                && !rest.contains(".list_variables()")
        })
        .collect()
}

fn list_sources(folder: &Path) -> Vec<PathBuf> {
    let entries = fs::read_dir(folder).unwrap();
    let paths = entries.map(|entry| entry.unwrap().path());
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
fn every_test_that_starts_a_program_gives_it_the_made_up_environment() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/commands");
    let sources = list_sources(&folder);
    assert!(sources.len() > 20, "{sources:?}");
    for source in sources {
        let text = fs::read_to_string(&source).unwrap();
        let found = find_programs_without_the_made_up_environment(&text);
        assert!(
            found.is_empty(),
            "{} starts a program without 'list_variables', so it could look for the real engine: {found:?}",
            source.display()
        );
    }
}

#[test]
fn one_program_with_the_made_up_environment_does_not_excuse_another() {
    let start = STARTS_OF_A_PROGRAM[0];
    let with = format!("fn a() {{\n    {start}\"x\").envs(home.list_variables());\n}}\n");
    let without = format!("fn b() {{\n    {start}\"y\").spawn();\n}}\n");
    let count = |text: &str| find_programs_without_the_made_up_environment(text).len();
    assert_eq!(count(&with), 0);
    for text in [
        format!("{with}{without}"),
        format!("{without}{with}"),
        format!("{start}\"y\").spawn();\n{with}"),
    ] {
        assert_eq!(count(&text), 1, "{text}");
    }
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
fn the_made_up_environment_hides_the_caches_of_the_developer() {
    let home = MadeUpHome::new();
    let known: Vec<&str> = list_variables_of_caches().collect();
    assert!(known.contains(&"npm_config_cache"), "{known:?}");
    let given = home.list_variables();
    for name in known {
        let mut values = given.iter().filter(|(given, _)| *given == name);
        let is_hidden = values.any(|(_, value)| value.as_os_str().is_empty());
        assert!(is_hidden, "{name} could lead to a real cache");
    }
}
