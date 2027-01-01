use super::{FILE, LEFT_OUT, accept, refuse, write_rule};
use crate::model::Risk;
use crate::rules::{Family, RuleBook};
use crate::safety::System;

#[test]
fn a_complete_rule_is_read_whole() {
    let rule = accept(&[
        ("risk", "'costly'"),
        ("caution", "'It is downloaded again'"),
        ("paths.linux", "['~/.tool/versions/*']"),
        ("paths.windows", "['%LOCALAPPDATA%/tool/*']"),
        ("skip_if_running", "['tool', 'Tool Helper']"),
        ("min_age_days", "3"),
        ("keep", "['settings']"),
        ("proof", "['.tool']"),
    ]);
    assert_eq!(rule.id, "tool-cache");
    assert_eq!(rule.name, "Tool cache");
    assert_eq!(rule.family, Family::Dev);
    assert_eq!(rule.risk, Risk::Costly);
    assert_eq!(rule.caution.as_deref(), Some("It is downloaded again"));
    assert_eq!(rule.source, "https://example.org/cache");
    assert_eq!(rule.skip_if_running, ["tool", "Tool Helper"]);
    assert_eq!(rule.min_age_days, 3);
    assert_eq!(rule.keep, ["settings"]);
    assert!(rule.owner.is_none() && rule.versions.is_none() && !rule.is_elevated);
    let systems: Vec<System> = rule.places.iter().map(|place| place.system).collect();
    assert_eq!(systems, [System::Linux, System::Windows]);
    assert!(rule.places.iter().all(|place| place.proof == [".tool"]));
}

#[test]
fn a_rule_without_a_source_is_refused() {
    refuse(&[("source", LEFT_OUT)], "missing field `source`");
    refuse(&[("source", "''")], "is not a source");
}

#[test]
fn two_rules_with_one_id_are_refused() {
    let rule = write_rule(&[]);
    let twice = format!("{rule}{rule}");
    let other = "rules/other.toml";
    for (files, first) in [
        (&[(FILE, twice.as_str())][..], FILE),
        (&[(other, rule.as_str()), (FILE, rule.as_str())], other),
    ] {
        let refusal = RuleBook::read(files).unwrap_err().to_string();
        assert!(refusal.starts_with(FILE), "{refusal}");
        assert!(refusal.contains("rule 'tool-cache'"), "{refusal}");
        assert!(
            refusal.contains(&format!("{first} already holds")),
            "{refusal}"
        );
    }
}

#[test]
fn an_unknown_key_is_refused() {
    for (key, value) in [
        ("skip_if_runing", "['tool']"),
        ("paths.freebsd", "['~/.cache/tool']"),
        ("versions", "{ curent = {} }"),
        ("versions", "{ current = { freebsd = '~/bin/tool' } }"),
        (
            "moved_by",
            "{ variable = 'A', replaces = { linux = '~/.cache/tool' }, whole = true }",
        ),
    ] {
        refuse(&[(key, value)], "unknown field");
    }
    for text in ["title = 'a'\n", "[[rules]]\n", "[rule]\n", "rule = []\n"] {
        let refusal = RuleBook::read(&[(FILE, text)]).unwrap_err().to_string();
        assert!(refusal.contains(FILE), "{refusal}");
        assert!(refusal.contains("below its own [[rule]]"), "{refusal}");
    }
}

#[test]
fn a_rule_without_a_known_family_or_risk_is_refused() {
    refuse(&[("family", "'devel'")], "unknown variant `devel`");
    refuse(&[("risk", "'harmless'")], "unknown variant `harmless`");
    refuse(&[("risk", LEFT_OUT)], "missing field `risk`");
    refuse(&[("min_age_days", "-1")], "-1");
}

#[test]
fn a_rule_without_a_system_is_refused() {
    refuse(&[("paths.linux", LEFT_OUT)], "names no path");
    refuse(&[("paths.linux", "[]")], "names no path");
    refuse(&[("paths.macos", "[]")], "names no path");
}

#[test]
fn a_file_that_holds_no_rule_or_is_no_toml_is_refused() {
    for (text, expected) in [("", "holds no rule"), ("[[rule]", "not valid TOML")] {
        let refusal = RuleBook::read(&[(FILE, text)]).unwrap_err().to_string();
        assert!(refusal.contains(FILE), "{refusal}");
        assert!(refusal.contains(expected), "{refusal}");
    }
}

#[test]
fn a_refused_rule_without_an_id_is_named_by_its_position() {
    let text = format!("{}{}", write_rule(&[]), write_rule(&[("id", LEFT_OUT)]));
    let refusal = RuleBook::read(&[(FILE, &text)]).unwrap_err().to_string();
    assert!(refusal.contains("rule number 2"), "{refusal}");
}

#[test]
fn a_costly_or_data_rule_needs_a_caution() {
    for risk in ["'costly'", "'data'"] {
        refuse(&[("risk", risk)], "has no caution");
        refuse(&[("risk", risk), ("caution", "' '")], "'caution' is empty");
        accept(&[("risk", risk), ("caution", "'It is downloaded again'")]);
    }
}

#[test]
fn a_name_that_shows_nothing_is_refused() {
    refuse(&[("name", "' '")], "'name' is empty");
}

#[test]
fn an_owner_command_is_refused_until_there_is_one() {
    for owner in ["'uv-cache-clean'", "['uv', 'cache', 'clean']"] {
        refuse(&[("owner", owner)], "knows no owner command");
    }
}

#[test]
fn an_id_is_lowercase_words_joined_by_dashes() {
    for id in [
        "",
        "-",
        "Npm",
        "npm_cache",
        "npm cache",
        "npm--cache",
        "-npm",
        "npm-",
        "npm/a",
        "caché",
    ] {
        refuse(&[("id", &format!("'{id}'"))], "is not an id");
    }
    for id in ["npm", "npm-cache", "7zip-cache", "python3-pip"] {
        assert_eq!(accept(&[("id", &format!("'{id}'"))]).id, id);
    }
}

#[test]
fn a_source_is_a_secure_address_or_an_observation() {
    for source in [
        "http://example.org/cache",
        "https://",
        "https:///cache",
        "https://example/cache",
        "https://example.org/a b",
        "example.org/cache",
        "the manual",
        "observed: Slack",
        "observed: Slack, Linux, 2027-01-10",
        "observed: Slack 4.41, Linux",
        "observed: Slack 4.41, BeOS, 2027-01-10",
        "observed: Slack 4.41, Linux, 2027-13-10",
        "observed: Slack 4.41, Linux, January",
        "observed: 4.41, Linux, 2027-01-10",
        "Observed: Slack 4.41, Linux, 2027-01-10",
    ] {
        refuse(&[("source", &format!("'{source}'"))], "is not a source");
    }
    for source in [
        "https://example.org",
        "https://example.org/cache#place",
        "observed: Slack 4.41, Linux, 2027-01-10",
        "observed: Visual Studio Code 1.99, macOS, 2027-01-10",
        "observed: Slack 4.41, Windows, 2027-01-10",
    ] {
        accept(&[("source", &format!("'{source}'"))]);
    }
}

#[test]
fn keep_and_versions_need_a_path_that_ends_with_a_star() {
    let star = ("paths.linux", "['~/.cache/tool/*']");
    let mixed = ("paths.linux", "['~/.cache/tool/*', '~/.cache/other']");
    for (key, value) in [("keep", "['settings']"), ("versions", "{}")] {
        refuse(&[(key, value)], "needs paths that end with '/*'");
        refuse(&[mixed, (key, value)], "needs paths that end with '/*'");
        accept(&[star, (key, value)]);
    }
}

#[test]
fn names_that_could_match_nothing_are_refused() {
    let star = ("paths.linux", "['~/.cache/tool/*']");
    for key in ["keep", "proof", "skip_if_running"] {
        for name in ["", " ", "a/b", r"a\b", "*", "a*", ".", ".."] {
            let names = format!("['good', '{name}']");
            refuse(&[star, (key, &names)], "is not a plain name");
        }
    }
}

#[test]
fn the_rules_of_a_book_are_found_by_id_and_by_system() {
    let both = write_rule(&[("id", "'both'"), ("paths.macos", "['~/.cache/tool']")]);
    let text = format!("{}{both}", write_rule(&[]));
    let book = RuleBook::read(&[(FILE, &text)]).unwrap();
    let list = |system| -> Vec<&str> {
        let rules = book.iterate_for(system);
        rules.map(|rule| rule.id.as_str()).collect()
    };
    assert_eq!(list(System::Linux), ["tool-cache", "both"]);
    assert_eq!(list(System::MacOs), ["both"]);
    assert!(list(System::Windows).is_empty());
    assert_eq!(book.find("both").unwrap().id, "both");
    assert!(book.find("bot").is_none());
}
