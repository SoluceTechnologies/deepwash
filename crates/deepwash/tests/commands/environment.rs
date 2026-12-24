use std::fs;
use std::path::{Path, PathBuf};

use crate::support::MadeUpHome;

const WAYS_TO_START_THE_PROGRAM: [&str; 2] = [
    concat!("CARGO_BIN_EXE_", "deepwash"),
    concat!("cargo_bin", "_cmd!"),
];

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
fn every_test_that_starts_the_program_gives_it_the_made_up_environment() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/commands");
    let mut checked = 0;
    for source in list_sources(&folder) {
        let text = fs::read_to_string(&source).unwrap();
        let count = |part: &str| text.matches(part).count();
        let started: usize = WAYS_TO_START_THE_PROGRAM.map(count).iter().sum();
        assert!(
            started == 0 || text.contains(".list_variables()"),
            "{} starts the program without 'list_variables', so it would look for the real engine",
            source.display()
        );
        checked += started;
    }
    assert!(checked > 5, "{checked}");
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
