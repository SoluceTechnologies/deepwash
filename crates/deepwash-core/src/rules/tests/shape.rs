use super::{FILE, LEFT_OUT, accept, refuse, write_rule};
use crate::model::{OwnerCommand, Risk};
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
        (
            "moved_by",
            "{ variable = 'A', replaces = { linux = '~/.tool' } }",
        ),
        ("proof", "['.tool']"),
    ]);
    assert_eq!(rule.id, "tool-cache");
    assert_eq!(rule.name, "Tool cache");
    assert_eq!(rule.family, Family::Dev);
    assert_eq!(rule.risk, Risk::Costly);
    assert_eq!(rule.caution.as_deref(), Some("It is downloaded again"));
    assert_eq!(rule.sources, ["https://example.org/cache"]);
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
fn a_rule_can_only_name_a_row() {
    for (owner, problem) in [
        ("'apt-get'", "is not an owner command"),
        ("'uv cache clean'", "is not an owner command"),
        ("''", "is not an owner command"),
        ("'apt-remove'", "is not an owner command"),
        ("'snap-remove'", "is not an owner command"),
        ("['uv', 'cache', 'clean']", "invalid type"),
    ] {
        refuse(&[("owner", owner)], problem);
    }
    refuse(
        &[
            ("owner", "'apt-clean'"),
            ("elevated", "true"),
            ("paths.linux", LEFT_OUT),
            ("paths.macos", "['/Library/Caches/tool']"),
        ],
        "an elevated rule has no owner command",
    );
}

#[test]
fn a_rule_with_a_command_needs_no_path_and_is_for_the_systems_of_its_row() {
    let without_paths = [("owner", "'apt-clean'"), ("paths.linux", LEFT_OUT)];
    let rule = accept(&without_paths);
    assert_eq!(rule.owner, Some(OwnerCommand::AptClean));
    assert!(rule.places.is_empty());
    assert!(rule.is_for(System::Linux) && !rule.is_for(System::MacOs));
    let with_paths = accept(&[("owner", "'apt-clean'")]);
    assert_eq!(with_paths.places.len(), 1);
}

#[test]
fn what_has_no_effect_beside_a_command_is_refused() {
    for (key, value) in [
        ("min_age_days", "3"),
        ("keep", "['a']"),
        ("versions", "{}"),
        ("proof", "['a']"),
    ] {
        let written = [
            ("owner", "'apt-clean'"),
            ("paths.linux", LEFT_OUT),
            (key, value),
        ];
        refuse(&written, "it names no path");
    }
}

#[test]
fn only_a_safe_rule_whose_command_shows_what_goes_is_ticked_by_default() {
    for (owner, risk, is_ticked) in [
        ("'uv-cache-clean'", "'safe'", true),
        ("'uv-cache-clean'", "'costly'\ncaution = 'slow'", false),
        ("'apt-clean'", "'safe'", false),
        ("'nix-garbage'", "'safe'", false),
    ] {
        let rule = accept(&[("owner", owner), ("risk", risk), ("paths.linux", LEFT_OUT)]);
        assert_eq!(rule.is_ticked_by_default(System::Linux), is_ticked);
    }
}

#[test]
fn a_rule_that_keeps_names_has_one_star_in_each_path() {
    let keep = ("keep", "['settings']");
    for path in ["~/.cache/tool/*/*", "~/.cache/tool/*/data/*"] {
        let paths = format!("['{path}']");
        refuse(&[("paths.linux", &paths), keep], "holds more than one '*'");
        accept(&[("paths.linux", &paths)]);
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
fn the_rules_of_a_book_are_found_by_id_and_by_system() {
    let paths = "['~/.cache/other']";
    let both = [
        ("id", "'both'"),
        ("paths.linux", paths),
        ("paths.macos", paths),
    ];
    let both = write_rule(&both);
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
