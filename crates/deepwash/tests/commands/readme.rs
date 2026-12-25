use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use crate::support::MadeUpHome;

const README: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../README.md");
const COMMANDS: [&str; 5] = ["purge", "docker", "history", "completion", "config"];
const COMMAND_OF_A_LATER_BETA: &str = "clean";
const OPTIONS_OF_OTHER_PROGRAMS: [&str; 6] = [
    "--check",
    "--git",
    "--ignore-missing",
    "--locked",
    "--repo",
    "--tag",
];

fn read_readme() -> String {
    fs::read_to_string(README).unwrap()
}

fn list_options(text: &str) -> BTreeSet<&str> {
    let words = text.split(|letter: char| !letter.is_ascii_lowercase() && letter != '-');
    words
        .filter(|word| word.starts_with("--") && word.len() > 3 && !word.starts_with("---"))
        .collect()
}

fn read_help(home: &MadeUpHome) -> String {
    let mut help = home.run(&["--help"]).results;
    for command in COMMANDS {
        help.push_str(&home.run(&[command, "--help"]).results);
    }
    help
}

#[test]
fn the_readme_names_every_option_and_no_other() {
    let readme = read_readme();
    let help = read_help(&MadeUpHome::new());
    let mut named = list_options(&readme);
    for option in OPTIONS_OF_OTHER_PROGRAMS {
        assert!(named.remove(option), "{option} is not in the README");
    }
    assert_eq!(named, list_options(&help));
}

#[test]
fn the_readme_names_every_command_and_no_other() {
    let readme = read_readme();
    let mut named = BTreeSet::new();
    for before in ["`deepwash ", "\ndeepwash ", "sudo deepwash "] {
        for after in readme.split(before).skip(1) {
            let word = after.split(|letter: char| !letter.is_ascii_lowercase());
            named.extend(word.take(1).filter(|word| !word.is_empty()));
        }
    }
    assert!(named.remove(COMMAND_OF_A_LATER_BETA));
    assert_eq!(named, BTreeSet::from(COMMANDS));
}

#[test]
fn the_links_of_the_readme_to_this_repository_lead_somewhere() {
    let readme = read_readme();
    let root = Path::new(README).parent().unwrap();
    let targets = readme.split("](").skip(1);
    let targets = targets.filter_map(|after| after.split([')', '#']).next());
    let files: Vec<&str> = targets
        .filter(|target| !target.is_empty() && !target.contains("://"))
        .collect();
    assert!(files.len() > 5, "{files:?}");
    for file in files {
        assert!(root.join(file).is_file(), "{file}");
    }
}
