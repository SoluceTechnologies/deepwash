use std::fmt;

use super::PathProblem;
use super::path_reach::{check_first_names, check_reach};
use super::words::is_plain_name;
use crate::safety::System;

const WILDCARD: &str = "*";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Start {
    Home,
    LocalAppData,
    RoamingAppData,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Component {
    Name(String),
    Wildcard,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathPattern {
    text: String,
    start: Start,
    components: Vec<Component>,
}

impl PathPattern {
    pub(super) fn read_place(system: System, text: &str) -> Result<Self, PathProblem> {
        let pattern = Self::read(system, text)?;
        check_reach(system, &pattern)?;
        Ok(pattern)
    }

    pub(super) fn read(system: System, text: &str) -> Result<Self, PathProblem> {
        let split = split_start(system, text);
        let (start, below) = split.ok_or(PathProblem::UnknownStart(system))?;
        let components = below.split('/').map(Component::read);
        let components = components.collect::<Result<_, _>>()?;
        let pattern = Self {
            text: text.to_string(),
            start,
            components,
        };
        check_first_names(system, &pattern)?;
        Ok(pattern)
    }

    pub fn start(&self) -> Start {
        self.start
    }

    pub fn components(&self) -> &[Component] {
        &self.components
    }

    pub fn list_fixed_components(&self) -> &[Component] {
        let mut components = self.components.iter();
        let count = components.position(Component::is_wildcard);
        &self.components[..count.unwrap_or(self.components.len())]
    }

    pub fn ends_with_wildcard(&self) -> bool {
        self.components.last().is_some_and(Component::is_wildcard)
    }

    pub(crate) fn list_components_below(&self, folder: &Self) -> Option<&[Component]> {
        if self.start != folder.start {
            return None;
        }
        self.components.strip_prefix(folder.components())
    }
}

impl fmt::Display for PathPattern {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.text)
    }
}

impl Component {
    fn read(text: &str) -> Result<Self, PathProblem> {
        if text == WILDCARD {
            return Ok(Self::Wildcard);
        }
        if is_plain_name(text) {
            return Ok(Self::Name(text.to_string()));
        }
        Err(PathProblem::NotAName(text.to_string()))
    }

    pub(super) fn is_wildcard(&self) -> bool {
        *self == Self::Wildcard
    }
}

fn split_start(system: System, text: &str) -> Option<(Start, &str)> {
    let starts: &[(&str, Start)] = match system {
        System::Windows => &[
            ("~/", Start::Home),
            ("%LOCALAPPDATA%/", Start::LocalAppData),
            ("%APPDATA%/", Start::RoamingAppData),
        ],
        System::Linux | System::MacOs => &[("~/", Start::Home)],
    };
    let mut starts = starts.iter();
    starts.find_map(|(written, start)| Some((*start, text.strip_prefix(written)?)))
}
