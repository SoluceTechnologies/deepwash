use super::row::{FIRST_VALUE, OwnerRow, PLACE, SECOND_VALUE};
use crate::model::SUDO;
use crate::safety::System;
use crate::sanitize::clean_text;

const PLAIN_IN_A_WORD: &str = "-_.:/=+,@%{}\\";

pub(super) type Variables = Vec<(&'static str, String)>;

pub(super) struct CommandLine {
    pub variables: Variables,
    pub arguments: Vec<String>,
}

impl CommandLine {
    pub fn fill(row: &OwnerRow, place: &str, extra: &[String], kept: Variables) -> Self {
        let pinned = row.variables.iter();
        let pinned = pinned.map(|(name, value)| (*name, fill(value, place, extra)));
        Self {
            variables: kept.into_iter().chain(pinned).collect(),
            arguments: fill_all(row.arguments, place, extra),
        }
    }

    pub fn list_words(&self, program: &str, uses_sudo: bool) -> Vec<String> {
        let variables = self.variables.iter();
        let variables = variables.map(|(name, value)| format!("{name}={value}"));
        let sudo = uses_sudo.then(|| SUDO.to_string());
        variables
            .chain(sudo)
            .chain([program.to_string()])
            .chain(self.arguments.iter().cloned())
            .collect()
    }
}

pub(super) fn fill_all(arguments: &[&str], place: &str, extra: &[String]) -> Vec<String> {
    let arguments = arguments.iter();
    arguments
        .map(|argument| fill(argument, place, extra))
        .collect()
}

pub(super) fn fill(text: &str, place: &str, extra: &[String]) -> String {
    let marks = [FIRST_VALUE, SECOND_VALUE].into_iter().zip(extra);
    let filled = marks.fold(text.to_string(), |text, (mark, value)| {
        text.replace(mark, value)
    });
    filled.replace(PLACE, place)
}

pub fn write_for_a_person(words: &[String]) -> String {
    let variables = words.iter().map_while(|word| split_variable(word));
    let variables: Vec<(&str, &str)> = variables.collect();
    let others = words.iter().skip(variables.len());
    let others = others.map(|word| quote(word, System::CURRENT));
    let variables = variables.into_iter();
    let variables =
        variables.map(|(name, value)| format!("{name}={}", quote(value, System::CURRENT)));
    variables.chain(others).collect::<Vec<_>>().join(" ")
}

fn split_variable(word: &str) -> Option<(&str, &str)> {
    let (name, value) = word.split_once('=')?;
    let is_allowed = |letter: char| letter.is_ascii_uppercase() || letter == '_';
    (!name.is_empty() && name.chars().all(is_allowed)).then_some((name, value))
}

pub(super) fn quote(word: &str, system: System) -> String {
    let word = clean_text(word.as_ref());
    let is_plain =
        |letter: char| letter.is_ascii_alphanumeric() || PLAIN_IN_A_WORD.contains(letter);
    match system {
        _ if !word.is_empty() && word.chars().all(is_plain) => word,
        System::Windows => format!("\"{word}\""),
        System::Linux | System::MacOs => format!("'{}'", word.replace('\'', r"'\''")),
    }
}
