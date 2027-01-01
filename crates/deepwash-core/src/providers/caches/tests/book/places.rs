use crate::rules::{Component, PathPattern, Place, Rule, Start};
use crate::safety::System;
use crate::safety::tests::open_caches::{choose_profiles, list_openings};

const MADE_UP_NAME: &str = "made-up";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Part {
    Name(String),
    Any,
}

pub fn list_places(rule: &Rule, system: System) -> impl Iterator<Item = &Place> {
    let places = rule.places.iter();
    places.filter(move |place| place.system == system)
}

pub fn split_below_home(pattern: &PathPattern) -> Vec<Part> {
    let start: &[&str] = match pattern.start() {
        Start::Home => &[],
        Start::LocalAppData => &["AppData", "Local"],
        Start::RoamingAppData => &["AppData", "Roaming"],
        Start::FilesystemRoot | Start::SystemRoot => {
            panic!("{pattern}: these checks do not know elevated rules yet")
        }
    };
    let start = start.iter().map(|name| Part::Name(name.to_string()));
    let below = pattern
        .components()
        .iter()
        .map(|component| match component {
            Component::Name(name) => Part::Name(name.clone()),
            Component::Wildcard => Part::Any,
        });
    start.chain(below).collect()
}

pub fn choose_names_for_the_wildcards(parts: &[Part], system: System) -> Vec<&'static str> {
    let written = fill(parts, "*");
    let mut openings = list_openings(system);
    if openings.any(|(_, opening)| opening == written) {
        choose_profiles(&written).to_vec()
    } else {
        vec![MADE_UP_NAME]
    }
}

pub fn fill(parts: &[Part], name: &str) -> String {
    let names = parts.iter().map(|part| match part {
        Part::Name(name) => name.as_str(),
        Part::Any => name,
    });
    names.collect::<Vec<_>>().join("/")
}
