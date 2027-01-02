use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use crate::support::MadeUpHome;

const COMMAND_THAT_NEEDS_NO_WORD: &str = "help";
const OPTIONS_OF_OTHER_PROGRAMS: [&str; 7] = [
    "--check",
    "--git",
    "--ignore-missing",
    "--locked",
    "--only-upgrade",
    "--repo",
    "--tag",
];
const PAGES: [&str; 7] = [
    "README.md",
    "DISTRIBUTION.md",
    "docs-public/migration-2.0.md",
    "docs-public/release-notes/2.0.0-beta.1.md",
    "docs-public/release-notes/2.0.0-beta.2.md",
    "docs-public/release-notes/2.0.0-beta.3.md",
    "docs-public/release-notes/2.0.0-beta.4.md",
];

fn locate(page: &str) -> PathBuf {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    PathBuf::from(root).join(page)
}

fn read(page: &str) -> String {
    fs::read_to_string(locate(page)).unwrap().replace('\r', "")
}

fn list_options(text: &str) -> BTreeSet<&str> {
    let words = text.split(|letter: char| !letter.is_ascii_lowercase() && letter != '-');
    words
        .filter(|word| word.starts_with("--") && word.len() > 3 && !word.starts_with("---"))
        .collect()
}

fn list_commands(help: &str) -> BTreeSet<&str> {
    let (_, after) = help.split_once("Commands:\n").unwrap();
    let lines = after.lines().take_while(|line| !line.is_empty());
    let names = lines.filter_map(|line| line.strip_prefix("  ")?.split(' ').next());
    names
        .filter(|name| !name.is_empty() && *name != COMMAND_THAT_NEEDS_NO_WORD)
        .collect()
}

fn list_headings(page: &str) -> Vec<String> {
    let mut is_code = false;
    let mut headings = Vec::new();
    for line in page.lines() {
        is_code ^= line.starts_with("```");
        if !is_code && line.starts_with('#') {
            headings.push(write_anchor(line.trim_start_matches('#').trim()));
        }
    }
    headings
}

fn write_anchor(heading: &str) -> String {
    let kept = heading.chars().filter_map(|letter| match letter {
        ' ' => Some('-'),
        '-' | '_' => Some(letter),
        _ => letter.is_alphanumeric().then_some(letter),
    });
    kept.collect::<String>().to_lowercase()
}

#[test]
fn the_readme_names_every_option_and_no_other() {
    let home = MadeUpHome::new();
    let mut help = home.run(&["--help"]).results;
    for command in list_commands(&help.clone()) {
        help.push_str(&home.run(&[command, "--help"]).results);
    }
    let readme = read("README.md");
    let mut named = list_options(&readme);
    for option in OPTIONS_OF_OTHER_PROGRAMS {
        assert!(named.remove(option), "{option} is not in the README");
    }
    assert_eq!(named, list_options(&help));
}

#[test]
fn the_readme_names_every_command_and_no_other() {
    let help = MadeUpHome::new().run(&["--help"]).results;
    let readme = read("README.md");
    let mut named = BTreeSet::new();
    for before in ["`deepwash ", "\ndeepwash ", "sudo deepwash "] {
        for after in readme.split(before).skip(1) {
            let word = after.split(|letter: char| !letter.is_ascii_lowercase());
            named.extend(word.take(1).filter(|word| !word.is_empty()));
        }
    }
    assert_eq!(named, list_commands(&help));
}

#[test]
fn every_link_between_the_public_pages_leads_to_a_file_and_a_heading() {
    let mut checked = 0;
    for page in PAGES {
        let text = read(page);
        for target in text.split("](").skip(1) {
            let target = target.split(')').next().unwrap();
            if target.contains("://") {
                continue;
            }
            let (file, anchor) = target.split_once('#').unwrap_or((target, ""));
            let file = if file.is_empty() {
                locate(page)
            } else {
                locate(page).with_file_name("").join(file)
            };
            assert!(file.is_file(), "{target} in {page}");
            if !anchor.is_empty() {
                let headings = list_headings(&fs::read_to_string(file).unwrap());
                let found = headings.iter().filter(|heading| *heading == anchor);
                assert_eq!(found.count(), 1, "{target} in {page}");
            }
            checked += 1;
        }
    }
    assert!(checked > 20, "{checked}");
}
