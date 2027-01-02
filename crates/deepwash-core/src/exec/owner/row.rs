use std::time::Duration;

use crate::model::OwnerCommand;
use crate::safety::System;

pub const PLACE: &str = "{place}";
pub const FIRST_VALUE: &str = "{0}";
pub const SECOND_VALUE: &str = "{1}";
pub const PRIVATE_FOLDER: &str = "{private}";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Emptied {
    Whole(&'static str),
    Part(&'static str),
    Nothing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reading {
    OldSnapRevisions,
    OldPackages,
    Removal(RemovalForm),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RemovalForm {
    Apt,
    Dnf,
    Zypper,
    Pacman,
    Snap,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AskedAgain {
    ByTheGuardOnly,
    WithTheRightsOfTheCommand,
    ForItsFolder,
}

#[derive(Debug, PartialEq, Eq)]
pub struct OwnerQuestion {
    pub variables: &'static [(&'static str, &'static str)],
    pub arguments: &'static [&'static str],
    pub ends_with_the_command: bool,
    pub needs_administrator: bool,
    pub asked_again: AskedAgain,
    pub answers_in_a_file: Option<&'static str>,
    pub reading: Reading,
}

#[derive(Debug, PartialEq, Eq)]
pub struct OwnerRow {
    pub command: OwnerCommand,
    pub system: System,
    pub program: &'static str,
    pub variables: &'static [(&'static str, &'static str)],
    pub arguments: &'static [&'static str],
    pub needs_administrator: bool,
    pub empties: Emptied,
    pub also_changes: &'static [&'static str],
    pub question: Option<OwnerQuestion>,
    pub by_hand: &'static [&'static str],
    pub kept_variables: &'static [&'static str],
    pub longest_time: Duration,
    pub sources: &'static [&'static str],
}

impl Emptied {
    pub fn write(self) -> &'static str {
        match self {
            Self::Whole(place) | Self::Part(place) => place,
            Self::Nothing => "",
        }
    }
}

impl OwnerRow {
    pub fn needs_a_private_folder(&self) -> bool {
        let mut arguments = self.arguments.iter();
        arguments.any(|argument| argument.contains(PRIVATE_FOLDER))
    }

    pub fn empties_a_folder(&self) -> bool {
        !self.empties.write().contains(FIRST_VALUE)
    }

    pub fn empties_its_whole_place(&self) -> bool {
        matches!(self.empties, Emptied::Whole(_)) && self.also_changes.is_empty()
    }

    pub fn shows_what_goes(&self) -> bool {
        self.question.is_some() || self.empties_its_whole_place()
    }

    pub fn may_be_preselected(&self) -> bool {
        self.shows_what_goes() && !self.needs_administrator
    }

    pub fn write_folder(&self) -> String {
        self.write_for_a_reader(self.empties.write())
    }

    pub fn write_what_else_changes(&self) -> Vec<String> {
        let folders = self.also_changes.iter();
        folders
            .map(|folder| self.write_for_a_reader(folder))
            .collect()
    }

    pub fn list_words(&self) -> Vec<String> {
        let variables = self.variables.iter();
        let variables =
            variables.map(|(name, value)| format!("{name}={}", self.write_for_a_reader(value)));
        let arguments = self.arguments.iter();
        let arguments = arguments.map(|argument| self.write_for_a_reader(argument));
        variables
            .chain([self.program.to_string()])
            .chain(arguments)
            .collect()
    }

    fn write_for_a_reader(&self, text: &str) -> String {
        text.replace(PLACE, self.empties.write())
            .replace(FIRST_VALUE, "NAME")
            .replace(SECOND_VALUE, "REVISION")
    }
}
