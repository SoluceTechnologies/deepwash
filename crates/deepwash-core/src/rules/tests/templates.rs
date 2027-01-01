use super::{LEFT_OUT, write_rule, write_table};
use crate::model::Risk;
use crate::rules::{Family, Rule, RuleBook};

pub const TEMPLATES: &str = "rules/made-up-templates.toml";
pub const APPLICATIONS: &str = "rules/made-up-applications.toml";
const COMPLETE_TEMPLATE: [(&str, &str); 5] = [
    ("id", "'shell'"),
    ("risk", "'safe'"),
    ("source", "'https://example.org/shell'"),
    ("user_data", "['*/Cache', 'ShaderCache']"),
    ("cache_root", "['*/Cache']"),
];
const COMPLETE_APPLICATION: [(&str, &str); 8] = [
    ("template", "'shell'"),
    ("id", "'editor-cache'"),
    ("name", "'Editor'"),
    ("family", "'apps'"),
    ("source", "'https://example.org/editor'"),
    ("skip_if_running", "['editor']"),
    ("user_data.linux", "['~/.config/editor']"),
    ("cache_root.linux", "['~/.cache/editor']"),
];

pub fn write_template(changes: &[(&str, &str)]) -> String {
    write_table("template", &COMPLETE_TEMPLATE, changes)
}

pub fn write_application(changes: &[(&str, &str)]) -> String {
    write_table("application", &COMPLETE_APPLICATION, changes)
}

pub fn read(template: &str, applications: &str) -> Result<Vec<Rule>, String> {
    let files = [(APPLICATIONS, applications), (TEMPLATES, template)];
    let book = RuleBook::read(&files).map_err(|error| error.to_string())?;
    Ok(book.iterate().cloned().collect())
}

pub fn accept_application(changes: &[(&str, &str)]) -> Rule {
    let rules = read(&write_template(&[]), &write_application(changes));
    let rules = rules.unwrap_or_else(|error| panic!("{changes:?}: {error}"));
    rules.into_iter().next().unwrap()
}

pub fn refuse(template: &str, applications: &str, expected: &[&str]) {
    let refusal = match read(template, applications) {
        Ok(_) => panic!("accepted: {template}{applications}"),
        Err(refusal) => refusal,
    };
    for expected in expected {
        assert!(refusal.contains(expected), "{expected}: {refusal}");
    }
}

pub fn refuse_application(changes: &[(&str, &str)], expected: &str) {
    let application = "application 'editor-cache': ";
    let expected = [APPLICATIONS, application, expected];
    refuse(&write_template(&[]), &write_application(changes), &expected);
}

pub fn refuse_template(changes: &[(&str, &str)], expected: &str) {
    let expected = [TEMPLATES, "template 'shell': ", expected];
    refuse(&write_template(changes), &write_application(&[]), &expected);
}

pub fn list_paths(rule: &Rule) -> Vec<String> {
    let places = rule.places.iter();
    places.map(|place| place.pattern.to_string()).collect()
}

#[test]
fn an_application_becomes_one_rule_with_every_place() {
    let rule = accept_application(&[
        (
            "user_data.linux",
            "['~/.config/editor', '~/.config/editor-beta']",
        ),
        ("user_data.windows", "['%LOCALAPPDATA%/Editor/User Data']"),
    ]);
    assert_eq!(rule.id, "editor-cache");
    assert_eq!(rule.name, "Editor");
    assert_eq!(rule.family, Family::Apps);
    assert_eq!(rule.risk, Risk::Safe);
    assert_eq!(rule.skip_if_running, ["editor"]);
    assert_eq!(
        rule.sources,
        ["https://example.org/editor", "https://example.org/shell"]
    );
    assert!(rule.caution.is_none() && rule.owner.is_none() && rule.versions.is_none());
    assert!(rule.keep.is_empty() && !rule.is_elevated && rule.min_age_days == 0);
    assert!(rule.places.iter().all(|place| place.moved_by.is_none()));
    assert_eq!(
        list_paths(&rule),
        [
            "~/.config/editor/*/Cache",
            "~/.config/editor/ShaderCache",
            "~/.config/editor-beta/*/Cache",
            "~/.config/editor-beta/ShaderCache",
            "~/.cache/editor/*/Cache",
            "%LOCALAPPDATA%/Editor/User Data/*/Cache",
            "%LOCALAPPDATA%/Editor/User Data/ShaderCache",
        ]
    );
}

#[test]
fn a_source_of_the_template_and_of_the_application_is_listed_once() {
    let rule = accept_application(&[("source", "'https://example.org/shell'")]);
    assert_eq!(rule.sources, ["https://example.org/shell"]);
}

#[test]
fn an_unknown_template_is_refused() {
    refuse_application(
        &[("template", "'shel'")],
        "no file holds the template 'shel'",
    );
    refuse_application(&[("template", LEFT_OUT)], "missing field `template`");
}

#[test]
fn a_second_template_with_the_same_id_is_refused() {
    let templates = write_template(&[]).repeat(2);
    let expected = [TEMPLATES, "template 'shell': ", "already holds a template"];
    refuse(&templates, &write_application(&[]), &expected);
}

#[test]
fn a_template_without_an_id_is_named_by_its_position() {
    let templates = format!("{}{}", write_template(&[]), write_template(&[("id", "''")]));
    let expected = [TEMPLATES, "template number 2: ", "is not an id"];
    refuse(&templates, &write_application(&[]), &expected);
}

#[test]
fn a_template_that_is_not_safe_gives_its_caution_to_every_application() {
    for risk in ["'costly'", "'data'"] {
        refuse_template(&[("risk", risk)], "has no caution");
        refuse_template(&[("risk", risk), ("caution", "' '")], "'caution' is empty");
    }
    let template = write_template(&[("risk", "'costly'"), ("caution", "'Loaded again'")]);
    let rules = read(&template, &write_application(&[])).unwrap();
    assert_eq!(rules[0].risk, Risk::Costly);
    assert_eq!(rules[0].caution.as_deref(), Some("Loaded again"));
}

#[test]
fn a_template_without_a_source_or_with_an_unknown_key_is_refused() {
    refuse_template(&[("source", LEFT_OUT)], "missing field `source`");
    refuse_template(&[("source", "'a page'")], "is not a source");
    refuse_template(&[("source", "[]")], "names no source");
    refuse_template(&[("skip_if_running", "['shell']")], "unknown field");
}

#[test]
fn rules_and_applications_stand_in_one_book() {
    let file = format!("{}{}", write_application(&[]), write_rule(&[]));
    let rules = read(&write_template(&[]), &file).unwrap();
    let ids: Vec<&str> = rules.iter().map(|rule| rule.id.as_str()).collect();
    assert_eq!(ids, ["tool-cache", "editor-cache"]);
}
