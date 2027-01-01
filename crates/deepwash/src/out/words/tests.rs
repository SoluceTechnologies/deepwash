use std::collections::HashSet;
use std::time::{Duration, SystemTime};

use deepwash_core::model::{Size, Tool};
use deepwash_core::rules::{Family, RuleBook};

use super::{describe_tool, name_family, name_tool, say_age, say_count, say_size};

#[test]
fn every_tool_has_its_own_words() {
    for words in [name_tool, describe_tool] {
        let different: HashSet<&str> = Tool::ALL.into_iter().map(words).collect();
        assert_eq!(different.len(), Tool::ALL.len(), "{different:?}");
    }
    let names = Tool::ALL.map(name_tool);
    assert_eq!(names, ["Clean", "Docker", "Purge", "Installer"]);
    assert_eq!(names.map(str::to_lowercase), Tool::ALL.map(Tool::name));
}

#[test]
fn every_family_of_the_rules_has_words_of_its_own() {
    let rules = RuleBook::load().unwrap();
    for rule in rules.iterate() {
        let words = name_family(rule.family);
        assert!(words.starts_with(char::is_uppercase), "{words}");
    }
    assert_ne!(name_family(Family::Dev), name_family(Family::Apps));
}

#[test]
fn a_size_that_is_not_exact_says_so() {
    assert_eq!(say_size(Size::Exact(1_200_000)), "1.2 MB");
    assert_eq!(say_size(Size::AtLeast(1_200_000)), "at least 1.2 MB");
    assert_eq!(say_size(Size::Estimated(1_200_000)), "estimated 1.2 MB");
    assert_eq!(say_size(Size::Unknown), "unknown size");
    assert_eq!(say_size(Size::AtLeast(0)), "unknown size");
    assert_eq!(say_size(Size::Exact(0)), "0 B");
}

#[test]
fn ages_are_whole_days_and_a_date_to_come_gives_none() {
    let now = SystemTime::now();
    let hours = |count: u64| Some(now - Duration::from_secs(count * 60 * 60));
    assert_eq!(say_age(hours(23), now), "today");
    assert_eq!(say_age(hours(47), now), "1 day ago");
    assert_eq!(say_age(hours(48), now), "2 days ago");
    assert_eq!(say_age(hours(24 * 3_650), now), "3650 days ago");
    assert_eq!(say_age(hours(24 * 3_651), now), "10+ years ago");
    assert_eq!(say_age(None, now), "unknown age");
    let tomorrow = now + Duration::from_secs(60 * 60 * 24);
    assert_eq!(say_age(Some(tomorrow), now), "unknown age");
}

#[test]
fn only_one_is_singular() {
    let counts = [0, 1, 2].map(|count| say_count(count, "item"));
    assert_eq!(counts, ["0 items", "1 item", "2 items"]);
}
