use std::fs;
use std::path::MAIN_SEPARATOR;

use crate::support::{MadeUpHome, NOTHING_REMOVED, create_file, is_there};

#[test]
fn exclude_unticks_an_item() {
    let home = MadeUpHome::new();
    let excluded = home.create_project("excluded");
    let other = home.create_project("other");
    let id = home.identify(&excluded);
    let ran = home.run(&["purge", "--apply", "--exclude", &id]);
    assert_eq!(ran.code, 0, "{}", ran.messages);
    assert!(ran.results.contains("excluded by --exclude"));
    assert!(is_there(&excluded));
    assert!(!is_there(&other));
}

#[test]
fn exclude_wins_over_select() {
    let home = MadeUpHome::new();
    let recent = home.create_project_of("recent", 1, 10);
    let id = home.identify(&recent);
    let both = ["purge", "--apply", "--select", &id, "--exclude", &id];
    assert_eq!(home.run(&both).code, 0);
    assert!(is_there(&recent));
    assert_eq!(home.run(&both[..4]).code, 0);
    assert!(!is_there(&recent));
}

#[test]
fn data_item_needs_select() {
    let home = MadeUpHome::new();
    let project = home.locate(&["Projects", "cloud"]);
    create_file(&project.join("terragrunt.hcl"), 30, 1);
    let cache = project.join(".terragrunt-cache");
    create_file(&cache.join("state").join("terraform.tfstate"), 30, 1);
    let id = home.identify(&cache);
    assert_eq!(home.run(&["purge", "--apply"]).code, 0);
    assert!(is_there(&cache));
    let ran = home.run(&["purge", "--apply", "--select", &id]);
    assert_eq!(ran.code, 0, "{}{}", ran.results, ran.messages);
    assert!(ran.results.contains("may only exist there"));
    assert!(!is_there(&cache));
}

#[test]
fn an_unknown_identifier_is_a_usage_error() {
    let home = MadeUpHome::new();
    let target = home.create_project("app");
    let id = home.identify(&target);
    let several = format!("{id},missing");
    for (option, value) in [
        ("--select", "missing"),
        ("--exclude", "missing"),
        ("--exclude", ""),
        ("--select", &several),
    ] {
        let ran = home.run(&["purge", "--apply", option, value]);
        assert_eq!(ran.code, 2, "{option} {value}");
        assert!(ran.messages.contains("Nothing was removed"));
    }
    assert!(is_there(&target));
}

#[test]
fn several_identifiers_are_accepted_in_each_form() {
    let home = MadeUpHome::new();
    let recent = ["one", "two", "with, comma"].map(|name| home.create_project_of(name, 1, 10));
    let ids = recent.each_ref().map(|target| home.identify(target));
    let first_two = format!("{}{MAIN_SEPARATOR},{}", ids[0], ids[1]);
    let ran = home.run(&[
        "purge", "--apply", "--select", &first_two, "--select", &ids[2],
    ]);
    assert_eq!(ran.code, 0, "{}{}", ran.results, ran.messages);
    assert!(recent.iter().all(|target| !is_there(target)));
}

#[test]
fn selecting_a_refused_item_removes_nothing_else_than_planned() {
    let home = MadeUpHome::new();
    let refused = home.create_refused_project("refused");
    let id = home.identify(&refused);
    for arguments in [
        &["purge", "--apply", "--select", &id][..],
        &["purge", "--select", &id],
    ] {
        let ran = home.run(arguments);
        assert_eq!(ran.code, 3, "{}", ran.results);
        let explains = ran.messages.contains("a Git repository of its own");
        assert!(explains, "{}", ran.messages);
        assert!(is_there(&refused));
    }
    let other = home.create_project("other");
    let ran = home.run(&["purge", "--apply", "--select", &id]);
    assert_eq!(ran.code, 0);
    assert!(ran.messages.contains("a Git repository of its own"));
    assert!(is_there(&refused));
    assert!(!is_there(&other));
}

#[test]
fn an_item_ticked_by_hand_still_shows_why_it_was_not_ticked() {
    let home = MadeUpHome::new();
    let recent = home.create_project_of("recent", 1, 10);
    let id = home.identify(&recent);
    let ran = home.run(&["purge", "--select", &id]);
    assert!(ran.results.contains("[x]"), "{}", ran.results);
    assert!(
        ran.results
            .contains("although it changed in the last 7 days")
    );
    assert_eq!(ran.results.lines().last(), Some(NOTHING_REMOVED));
    fs::metadata(recent).unwrap();
}

#[test]
fn a_choice_before_the_command_is_refused_and_never_lost() {
    let home = MadeUpHome::new();
    let targets = ["one", "two"].map(|name| home.create_project(name));
    let ids = targets.each_ref().map(|target| home.identify(target));
    for (option, before, after) in [
        ("--exclude", ids[0].as_str(), ids[1].as_str()),
        ("--select", &ids[0], &ids[1]),
        ("--min-size", "1G", "1"),
        ("--older-than", "90", "1"),
    ] {
        let joined = format!("{option}={before}");
        for arguments in [
            &[option, before, "purge", option, after, "--apply"][..],
            &[option, before, "purge", "--apply"],
            &[&joined, "purge", "--apply"],
        ] {
            let ran = home.run(arguments);
            assert_eq!(ran.code, 2, "{arguments:?}");
            let new_place = format!("deepwash purge {option}");
            assert!(ran.messages.contains(&new_place), "{}", ran.messages);
            assert!(targets.iter().all(|target| is_there(target)));
        }
    }
}

#[test]
fn a_repeated_filter_is_an_error_and_a_repeated_choice_adds_up() {
    let home = MadeUpHome::new();
    let targets = ["one", "two"].map(|name| home.create_project(name));
    let ids = targets.each_ref().map(|target| home.identify(target));
    for (option, values) in [("--min-size", ["1G", "1"]), ("--older-than", ["90", "1"])] {
        let ran = home.run(&["purge", "--apply", option, values[0], option, values[1]]);
        assert_eq!(ran.code, 2, "{option}");
    }
    let ran = home.run(&[
        "purge",
        "--apply",
        "--exclude",
        &ids[0],
        "--exclude",
        &ids[1],
    ]);
    assert_eq!(ran.code, 0, "{}", ran.messages);
    assert!(targets.iter().all(|target| is_there(target)));
}

#[test]
fn the_real_path_of_an_item_is_accepted_like_its_identifier() {
    let home = MadeUpHome::new();
    let targets = ["100%", "50%"].map(|name| home.create_project(name));
    let ids = targets.each_ref().map(|target| home.identify(target));
    assert!(ids[0].contains("100%25"), "{}", ids[0]);
    let (_, document) = home.run_json(&["purge"]);
    let items = document["items"].as_array().unwrap();
    let find_path = |id: &str| {
        let item = items.iter().find(|item| item["id"] == id);
        item.unwrap()["path"].as_str().unwrap().to_string()
    };
    let path = find_path(&ids[0]);
    let ran = home.run(&["purge", "--apply", "--exclude", &path]);
    assert_eq!(ran.code, 0, "{}", ran.messages);
    assert!(is_there(&targets[0]));
    assert!(!is_there(&targets[1]));
    let with_end = format!("{path}{MAIN_SEPARATOR}");
    let ran = home.run(&["purge", "--apply", "--select", &with_end]);
    assert_eq!(ran.code, 0, "{}", ran.messages);
    assert!(!is_there(&targets[0]));
}

#[test]
fn a_name_that_means_two_items_is_refused() {
    let home = MadeUpHome::new();
    let targets = ["100%", "100%25"].map(|name| home.create_project(name));
    let ids = targets.each_ref().map(|target| home.identify(target));
    for option in ["--exclude", "--select"] {
        let ran = home.run(&["purge", "--apply", option, &ids[0]]);
        assert_eq!(ran.code, 2, "{}", ran.results);
        assert!(ran.messages.contains("two items"), "{}", ran.messages);
        assert!(targets.iter().all(|target| is_there(target)));
    }
    let ran = home.run(&["purge", "--apply", "--exclude", &ids[1]]);
    assert_eq!(ran.code, 0, "{}", ran.messages);
    assert!(is_there(&targets[1]));
    assert!(!is_there(&targets[0]));
}
