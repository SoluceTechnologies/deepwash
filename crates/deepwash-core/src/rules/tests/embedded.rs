use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use crate::rules::RuleBook;
use crate::rules::files::FILES;
use crate::safety::System;

fn read_folder(folder: &Path, name: &str, files: &mut BTreeMap<String, String>) {
    for entry in fs::read_dir(folder).unwrap() {
        let entry = entry.unwrap();
        let name = format!("{name}/{}", entry.file_name().to_str().unwrap());
        if entry.file_type().unwrap().is_dir() {
            read_folder(&entry.path(), &name, files);
        } else {
            files.insert(name, fs::read_to_string(entry.path()).unwrap());
        }
    }
}

#[test]
fn every_file_of_the_rules_folder_is_embedded() {
    let mut on_disk = BTreeMap::new();
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("rules");
    read_folder(&folder, "rules", &mut on_disk);
    let embedded = FILES.iter();
    let embedded: Vec<(String, String)> = embedded
        .map(|(name, text)| (name.to_string(), text.to_string()))
        .collect();
    assert_eq!(embedded, Vec::from_iter(on_disk));
}

#[test]
fn no_rule_file_holds_a_comment() {
    for (name, text) in FILES {
        let comment = text.lines().find(|line| line.trim_start().starts_with('#'));
        assert_eq!(comment, None, "{name}");
    }
}

#[test]
fn the_embedded_rules_load() {
    let book = RuleBook::load().unwrap_or_else(|error| panic!("{error}"));
    for system in [System::Linux, System::MacOs, System::Windows] {
        assert!(book.iterate_for(system).count() >= 3, "{system:?}");
    }
    for id in ["npm-cache", "pnpm-cache", "playwright-browsers"] {
        assert!(book.find(id).is_some(), "{id}");
    }
    assert!(std::ptr::eq(book, RuleBook::load().unwrap()));
}
