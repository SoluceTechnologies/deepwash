mod applications;
mod beginnings;
mod embedded;
mod moves;
mod overlaps;
mod paths;
mod reach;
mod shape;
mod template_application;
mod template_names;
mod templates;
mod words;

use super::{PathPattern, Rule, RuleBook};

const FILE: &str = "rules/made-up.toml";
const COMPLETE_RULE: [(&str, &str); 6] = [
    ("id", "'tool-cache'"),
    ("name", "'Tool cache'"),
    ("family", "'dev'"),
    ("risk", "'safe'"),
    ("source", "'https://example.org/cache'"),
    ("paths.linux", "['~/.cache/tool']"),
];
const LEFT_OUT: &str = "";
const SYSTEMS: [&str; 3] = ["linux", "macos", "windows"];

fn write_rule(changes: &[(&str, &str)]) -> String {
    write_table("rule", &COMPLETE_RULE, changes)
}

fn write_table(kind: &str, complete: &[(&str, &str)], changes: &[(&str, &str)]) -> String {
    let is_changed = |key: &str| changes.iter().any(|(changed, _)| *changed == key);
    let unchanged = complete.iter().filter(|(key, _)| !is_changed(key));
    let lines = unchanged.chain(changes);
    let lines = lines.filter(|(_, value)| *value != LEFT_OUT);
    let lines: Vec<String> = lines
        .map(|(key, value)| format!("{key} = {value}\n"))
        .collect();
    format!("[[{kind}]]\n{}", lines.concat())
}

fn accept(changes: &[(&str, &str)]) -> Rule {
    let book = RuleBook::read(&[(FILE, &write_rule(changes))]);
    let book = book.unwrap_or_else(|error| panic!("{changes:?}: {error}"));
    book.iterate().next().unwrap().clone()
}

fn refuse(changes: &[(&str, &str)], expected: &str) {
    let refusal = match RuleBook::read(&[(FILE, &write_rule(changes))]) {
        Ok(_) => panic!("accepted: {changes:?}"),
        Err(error) => error.to_string(),
    };
    assert!(refusal.contains(FILE), "{changes:?}: {refusal}");
    assert!(refusal.contains("rule "), "{changes:?}: {refusal}");
    assert!(refusal.contains(expected), "{changes:?}: {refusal}");
}

fn refuse_path(system: &str, path: &str, expected: &str) {
    let key = format!("paths.{system}");
    let paths = format!("['~/.good/place', '{path}']");
    refuse(&[("paths.linux", LEFT_OUT), (&key, &paths)], expected);
}

fn accept_path(system: &str, path: &str) -> PathPattern {
    let key = format!("paths.{system}");
    let paths = format!("['{path}']");
    let rule = accept(&[("paths.linux", LEFT_OUT), (&key, &paths)]);
    rule.places[0].pattern.clone()
}
