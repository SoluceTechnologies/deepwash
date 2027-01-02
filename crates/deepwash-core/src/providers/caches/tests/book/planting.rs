use std::path::{Path, PathBuf};

use super::places::{Part, choose_names_for_the_wildcards, fill, list_places, split_below_home};
use crate::model::{Item, Plan};
use crate::providers::caches::tests::fixtures::write_aged_file;
use crate::rules::{Rule, RuleBook};
use crate::safety::System;

const AGE_IN_DAYS: u32 = 4_000;
const OLD_VERSION: &str = "1.0";
const VERSIONS_THAT_STAY: [&str; 3] = ["2.0", "3.0", "beta"];

pub struct Planted {
    pub rule: String,
    pub path: PathBuf,
}

pub fn plant_book(home: &Path, book: &RuleBook) -> Vec<Planted> {
    let mut planted = Vec::new();
    for rule in book.iterate_for(System::CURRENT) {
        for place in list_places(rule, System::CURRENT) {
            let parts = split_below_home(&place.pattern);
            let places = plant_place(home, rule, &parts).into_iter();
            planted.extend(places.map(|path| Planted {
                rule: rule.id.clone(),
                path,
            }));
        }
    }
    planted
}

fn plant_place(home: &Path, rule: &Rule, parts: &[Part]) -> Vec<PathBuf> {
    let names = choose_names_for_the_wildcards(parts, System::CURRENT);
    let places = names.iter().map(|name| {
        let (last, above) = parts.split_last().unwrap();
        let folder = locate(home, &fill(above, name));
        let chosen = match last {
            Part::Name(last) => last,
            Part::Any if rule.versions.is_some() => OLD_VERSION,
            Part::Any => name,
        };
        plant_what_must_stay(&folder, last, rule);
        write(&folder.join(chosen).join("deep/entry"));
        write(&folder.join(chosen).join("entry"));
        folder.join(chosen)
    });
    places.collect()
}

fn plant_what_must_stay(folder: &Path, last: &Part, rule: &Rule) {
    let beside = match last {
        Part::Name(name) => folder.join(name),
        Part::Any => {
            let versions = rule.versions.iter().flat_map(|_| VERSIONS_THAT_STAY);
            for name in rule.keep.iter().map(String::as_str).chain(versions) {
                write(&folder.join(name).join("kept"));
            }
            folder.to_path_buf()
        }
    };
    let name = beside.file_name().unwrap().to_str().unwrap();
    write(
        &beside
            .with_file_name(format!("{name}.backup"))
            .join("letter"),
    );
    write(&beside.with_file_name(format!("{name}.backup.txt")));
    write(&beside.parent().unwrap().join("letter"));
}

fn write(file: &Path) {
    write_aged_file(file, AGE_IN_DAYS);
}

fn locate(home: &Path, below: &str) -> PathBuf {
    let names = below.split('/');
    names.fold(home.to_path_buf(), |folder, name| folder.join(name))
}

pub fn find_differences(
    home: &Path,
    book: &RuleBook,
    planted: &[Planted],
    plan: &Plan,
) -> Vec<String> {
    let is_listed = |place: &&Planted| {
        let mut items = plan.items.iter();
        items.any(|item| item.find_path() == Some(&place.path) && read_rule(item) == place.rule)
    };
    let missing = planted.iter().filter(|place| !is_listed(place));
    let missing =
        missing.map(|place| format!("{}: {} is missing", place.rule, place.path.display()));
    let is_planted = |item: &&Item| {
        let mut planted = planted.iter();
        planted.any(|place| Some(place.path.as_path()) == item.find_path())
    };
    let added = plan.items.iter().filter(|item| !is_planted(item));
    let unexplained = added.filter(|item| !is_a_match(home, book, item));
    let unexplained = unexplained.map(|item| format!("{} was not planted", item.id));
    missing.chain(unexplained).collect()
}

fn read_rule(item: &Item) -> &str {
    &item.details[0].1
}

fn is_a_match(home: &Path, book: &RuleBook, item: &Item) -> bool {
    let below = item.find_path().unwrap().strip_prefix(home).unwrap();
    let names: Vec<&str> = below.iter().map(|name| name.to_str().unwrap()).collect();
    let rule = book.find(read_rule(item)).unwrap();
    if rule.versions.is_some()
        || rule
            .keep
            .iter()
            .any(|kept| names.last() == Some(&kept.as_str()))
    {
        return false;
    }
    list_places(rule, System::CURRENT).any(|place| {
        let parts = split_below_home(&place.pattern);
        let mut pairs = parts.iter().zip(&names);
        parts.len() == names.len()
            && parts.contains(&Part::Any)
            && pairs.all(|(part, name)| match part {
                Part::Name(part) => part == name,
                Part::Any => true,
            })
    })
}
