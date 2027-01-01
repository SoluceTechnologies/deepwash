use std::sync::LazyLock;

use toml_edit::{DocumentMut, Table, de};

use super::files::FILES;
use super::read_rule::read_rule;
use super::{Place, Rule, RuleError, RuleProblem};
use crate::safety::System;

static EMBEDDED: LazyLock<Result<RuleBook, RuleError>> = LazyLock::new(|| RuleBook::read(FILES));

#[derive(Debug)]
pub struct RuleBook {
    rules: Vec<Rule>,
}

impl RuleBook {
    pub fn load() -> Result<&'static Self, RuleError> {
        EMBEDDED.as_ref().map_err(Clone::clone)
    }

    pub(crate) fn read(files: &[(&str, &str)]) -> Result<Self, RuleError> {
        let mut read: Vec<(&str, Rule)> = Vec::new();
        for (file, text) in files {
            for rule in read_file(file, text)? {
                for (first_file, first) in &read {
                    check_against(file, &rule, first_file, first)?;
                }
                read.push((file, rule));
            }
        }
        let rules = read.into_iter().map(|(_, rule)| rule).collect();
        Ok(Self { rules })
    }

    pub fn iterate(&self) -> impl Iterator<Item = &Rule> {
        self.rules.iter()
    }

    pub fn iterate_for(&self, system: System) -> impl Iterator<Item = &Rule> {
        self.iterate()
            .filter(move |rule| rule.places.iter().any(|place| place.system == system))
    }

    pub fn find(&self, id: &str) -> Option<&Rule> {
        self.iterate().find(|rule| rule.id == id)
    }
}

fn check_against(file: &str, rule: &Rule, first_file: &str, first: &Rule) -> Result<(), RuleError> {
    let (file, id) = (file.to_string(), rule.id.clone());
    let first_file = first_file.to_string();
    if first.id == id {
        return Err(RuleError::RepeatedId {
            file,
            id,
            first_file,
        });
    }
    let is_held = |place: &&Place| {
        let mut others = first.places.iter();
        others.any(|other| {
            other.system == place.system
                && (other.pattern).is_same_path(&place.pattern, place.system)
        })
    };
    match rule.places.iter().find(is_held) {
        Some(place) => Err(RuleError::RepeatedPath {
            file,
            id,
            path: place.pattern.to_string(),
            first_id: first.id.clone(),
            first_file,
        }),
        None => Ok(()),
    }
}

fn read_file(file: &str, text: &str) -> Result<Vec<Rule>, RuleError> {
    let document: DocumentMut =
        text.parse()
            .map_err(|error: toml_edit::TomlError| RuleError::InvalidSyntax {
                file: file.to_string(),
                message: error.to_string(),
            })?;
    let mut rules = Vec::new();
    for (key, item) in document.iter() {
        let tables = item.as_array_of_tables().filter(|_| key == "rule");
        let tables = tables.ok_or_else(|| RuleError::NotARule {
            file: file.to_string(),
            key: key.to_string(),
        })?;
        for (index, table) in tables.iter().enumerate() {
            let rule = read_table(table).map_err(|problem| RuleError::Refused {
                file: file.to_string(),
                rule: name_rule(table, index + 1),
                problem,
            })?;
            rules.push(rule);
        }
    }
    if rules.is_empty() {
        let file = file.to_string();
        return Err(RuleError::NoRule { file });
    }
    Ok(rules)
}

fn read_table(table: &Table) -> Result<Rule, RuleProblem> {
    let written = de::from_document(DocumentMut::from(table.clone()));
    read_rule(written.map_err(|error| RuleProblem::WrongKey(describe(&error)))?)
}

fn describe(error: &de::Error) -> String {
    let message = error.to_string();
    message.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn name_rule(table: &Table, position: usize) -> String {
    let id = table.get("id").and_then(toml_edit::Item::as_str);
    match id.filter(|id| !id.is_empty()) {
        Some(id) => format!("'{id}'"),
        None => format!("number {position}"),
    }
}
