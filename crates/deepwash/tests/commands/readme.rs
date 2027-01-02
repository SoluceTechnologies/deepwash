use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use crate::support::MadeUpHome;

const COMMAND_THAT_NEEDS_NO_WORD: &str = "help";
const OPTIONS_OF_OTHER_PROGRAMS: [&str; 5] = [
    "--check",
    "--ignore-missing",
    "--locked",
    "--only-upgrade",
    "--repo",
];
const LONGEST_README: usize = 700;
const PAGES_ABOUT_OTHER_VERSIONS: [&str; 1] = ["migration-2.0.md"];

fn locate(page: &str) -> PathBuf {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    PathBuf::from(root).join(page)
}

fn read(page: &str) -> String {
    fs::read_to_string(locate(page)).unwrap().replace('\r', "")
}

fn list_pages() -> Vec<String> {
    let folder = fs::read_dir(locate("docs-public")).unwrap();
    let names = folder.map(|entry| entry.unwrap().file_name().into_string().unwrap());
    let pages = names.filter(|name| name.ends_with(".md"));
    let mut pages: Vec<String> = pages.map(|name| format!("docs-public/{name}")).collect();
    pages.push("README.md".into());
    pages.sort();
    pages
}

fn read_documentation() -> String {
    let pages = list_pages().into_iter();
    let current = pages.filter(|page| {
        let is_about = |name: &&str| page.ends_with(*name);
        !PAGES_ABOUT_OTHER_VERSIONS.iter().any(is_about)
    });
    current.map(|page| read(&page)).collect()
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
fn the_documentation_names_every_option_and_no_other() {
    let home = MadeUpHome::new();
    let mut help = home.run(&["--help"]).results;
    for command in list_commands(&help.clone()) {
        help.push_str(&home.run(&[command, "--help"]).results);
    }
    let pages = read_documentation();
    let mut named = list_options(&pages);
    for option in OPTIONS_OF_OTHER_PROGRAMS {
        assert!(named.remove(option), "{option} is not in the documentation");
    }
    assert_eq!(named, list_options(&help));
}

#[test]
fn the_documentation_names_every_command_and_no_other() {
    let help = MadeUpHome::new().run(&["--help"]).results;
    let pages = read_documentation();
    let mut named = BTreeSet::new();
    for before in ["`deepwash ", "\ndeepwash ", "sudo deepwash "] {
        for after in pages.split(before).skip(1) {
            let word = after.split(|letter: char| !letter.is_ascii_lowercase());
            named.extend(word.take(1).filter(|word| !word.is_empty()));
        }
    }
    assert_eq!(named, list_commands(&help));
}

#[test]
fn every_link_between_the_public_pages_leads_to_a_file_and_a_heading() {
    let mut checked = 0;
    for page in list_pages() {
        let text = read(&page);
        for target in text.split("](").skip(1) {
            let target = target.split(')').next().unwrap();
            if target.contains("://") {
                continue;
            }
            let (file, anchor) = target.split_once('#').unwrap_or((target, ""));
            let file = if file.is_empty() {
                locate(&page)
            } else {
                locate(&page).with_file_name("").join(file)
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
    assert!(checked > 50, "{checked}");
}

#[test]
fn the_readme_stays_short_and_leads_to_every_page() {
    let readme = read("README.md");
    let words = readme.split_whitespace().count();
    assert!(words < LONGEST_README, "{words}");
    let index = read("docs-public/README.md");
    for page in list_pages() {
        let name = page.trim_start_matches("docs-public/");
        let is_named = index.contains(&format!("]({name})"));
        assert!(is_named || name == "README.md", "{page}");
    }
}
