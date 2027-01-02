use super::row::{FIRST_VALUE, OwnerRow, PLACE, SECOND_VALUE};
use crate::model::{PassedOn, SUDO};
use crate::safety::System;
use crate::sanitize::clean_text;

pub(super) const HOME_OF_ROOT: &str = "-H";
pub(super) const SUDO_AS_SHOWN: [&str; 2] = [SUDO, HOME_OF_ROOT];
const PLAIN_IN_A_WORD: &str = "-_.:/=+,@%{}\\";

pub(super) struct CommandLine {
    pub variables: Vec<(&'static str, String)>,
    pub arguments: Vec<String>,
}

impl CommandLine {
    pub fn fill(row: &OwnerRow, place: &str, extra: &[String]) -> Self {
        let variables = row.variables.iter();
        let variables = variables.map(|(name, value)| (*name, fill(value, place, extra)));
        Self {
            variables: variables.collect(),
            arguments: fill_all(row.arguments, place, extra),
        }
    }

    pub fn list_words(&self, program: &str, uses_sudo: bool) -> Vec<String> {
        let variables = self.variables.iter();
        let variables = variables.map(|(name, value)| format!("{name}={value}"));
        let sudo = uses_sudo.then_some(SUDO_AS_SHOWN).into_iter().flatten();
        variables
            .chain(sudo.map(str::to_string))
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

pub fn write_with_variables(words: &[String], passed_on: &[PassedOn]) -> String {
    let command = write_for_a_person(words);
    if passed_on.is_empty() {
        return command;
    }
    format!(
        "{command} (with {} from your environment)",
        name_variables(passed_on)
    )
}

pub(super) fn name_variables(passed_on: &[PassedOn]) -> String {
    let names: Vec<&str> = passed_on.iter().map(PassedOn::name).collect();
    names.join(", ")
}

pub fn write_an_uninstaller(words: &[String]) -> String {
    let Some((program, arguments)) = words.split_first() else {
        return String::new();
    };
    let quoted = [format!("\"{program}\"")].into_iter();
    let words: Vec<String> = quoted.chain(arguments.iter().cloned()).collect();
    clean_text(words.join(" ").as_ref())
}

pub(super) fn write_for_a_person(words: &[String]) -> String {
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
