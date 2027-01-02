use serde::de::DeserializeOwned;
use toml_edit::{DocumentMut, Item, Table, de};

use super::{RuleError, RuleProblem};

pub(super) const RULE: &str = "rule";
pub(super) const TEMPLATE: &str = "template";
pub(super) const APPLICATION: &str = "application";
const KINDS: [&str; 3] = [RULE, TEMPLATE, APPLICATION];

pub(super) struct RuleFile<'a> {
    pub name: &'a str,
    document: DocumentMut,
}

impl<'a> RuleFile<'a> {
    pub fn parse(name: &'a str, text: &str) -> Result<Self, RuleError> {
        let file = || name.to_string();
        let parsed = text.parse::<DocumentMut>();
        let document = parsed.map_err(|error| RuleError::InvalidSyntax {
            file: file(),
            message: error.to_string(),
        })?;
        if document.is_empty() {
            return Err(RuleError::NoRule { file: file() });
        }
        for (key, item) in document.iter() {
            let tables = item.as_array_of_tables();
            if !KINDS.contains(&key) || tables.is_none_or(|tables| tables.is_empty()) {
                let key = key.to_string();
                return Err(RuleError::NotARule { file: file(), key });
            }
        }
        Ok(Self { name, document })
    }

    pub fn read_each<Written: DeserializeOwned, Entry>(
        &self,
        kind: &str,
        mut read: impl FnMut(Written) -> Result<Entry, RuleProblem>,
    ) -> Result<Vec<Entry>, RuleError> {
        let tables = self.document.get(kind);
        let tables = tables.and_then(Item::as_array_of_tables);
        let tables = tables.into_iter().flatten().enumerate();
        let entries = tables.map(|(index, table)| {
            let entry = read_table(table).and_then(&mut read);
            entry.map_err(|problem| RuleError::Refused {
                file: self.name.to_string(),
                entry: name_entry(kind, table, index + 1),
                problem,
            })
        });
        entries.collect()
    }
}

fn read_table<Written: DeserializeOwned>(table: &Table) -> Result<Written, RuleProblem> {
    let written = de::from_document(DocumentMut::from(table.clone()));
    written.map_err(|error| RuleProblem::WrongKey(describe(&error)))
}

fn describe(error: &de::Error) -> String {
    let message = error.to_string();
    message.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub(super) fn name_by_id(kind: &str, id: &str) -> String {
    format!("{kind} '{id}'")
}

fn name_entry(kind: &str, table: &Table, position: usize) -> String {
    let id = table.get("id").and_then(Item::as_str);
    match id.filter(|id| !id.is_empty()) {
        Some(id) => name_by_id(kind, id),
        None => format!("{kind} number {position}"),
    }
}
