use super::row::{FIRST_VALUE, OwnerRow, PLACE, PRIVATE_FOLDER, SECOND_VALUE};
use crate::model::{PassedOn, SUDO};
use crate::safety::System;
use crate::sanitize::clean_text;

const NAME_OF_A_PRIVATE_FOLDER: &str = "TRANSACTION";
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
        let sudo = uses_sudo.then(|| SUDO.to_string());
        variables
            .chain(sudo)
            .chain([program.to_string()])
            .chain(
                self.arguments
                    .iter()
                    .map(|argument| write_private_folder(argument)),
            )
            .collect()
    }

    pub fn put_folder(&mut self, folder: &str) {
        for argument in &mut self.arguments {
            *argument = argument.replace(PRIVATE_FOLDER, folder);
        }
    }
}

fn write_private_folder(argument: &str) -> String {
    argument.replace(PRIVATE_FOLDER, NAME_OF_A_PRIVATE_FOLDER)
}

pub(super) fn write_by_hand(row: &OwnerRow, words: &[String], values: &[String]) -> String {
    if row.by_hand.is_empty() {
        return write_for_a_person(words);
    }
    let sudo = words.iter().filter(|word| *word == SUDO).cloned();
    let own = fill_all(row.by_hand, "", values);
    write_for_a_person(&sudo.chain(own).collect::<Vec<_>>())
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
