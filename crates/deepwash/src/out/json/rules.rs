use deepwash_core::rules::{Place, Rule};
use deepwash_core::safety::System;
use serde::Serialize;

use super::entries::name_risk;
use crate::out::words::name_system;

#[derive(Debug, Serialize)]
pub struct RuleEntry {
    pub id: String,
    pub name: String,
    pub family: &'static str,
    pub risk: &'static str,
    pub systems: Vec<String>,
    pub paths: Vec<PlaceEntry>,
    pub source: Vec<String>,
    pub caution: Option<String>,
    pub running: Vec<String>,
    pub min_age_days: u32,
}

#[derive(Debug, Serialize)]
pub struct PlaceEntry {
    pub system: String,
    pub path: String,
}

impl From<&Rule> for RuleEntry {
    fn from(rule: &Rule) -> Self {
        let mut systems: Vec<String> = Vec::new();
        for place in &rule.places {
            let system = write_system(place.system);
            if !systems.contains(&system) {
                systems.push(system);
            }
        }
        Self {
            id: rule.id.clone(),
            name: rule.name.clone(),
            family: rule.family.name(),
            risk: name_risk(rule.risk),
            systems,
            paths: rule.places.iter().map(PlaceEntry::from).collect(),
            source: rule.sources.clone(),
            caution: rule.caution.clone(),
            running: rule.skip_if_running.clone(),
            min_age_days: rule.min_age_days,
        }
    }
}

impl From<&Place> for PlaceEntry {
    fn from(place: &Place) -> Self {
        Self {
            system: write_system(place.system),
            path: place.pattern.to_string(),
        }
    }
}

fn write_system(system: System) -> String {
    name_system(system).to_lowercase()
}
