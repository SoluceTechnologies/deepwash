use deepwash_core::exec::OwnerRow;
use deepwash_core::rules::{Place, Rule};
use deepwash_core::safety::System;
use serde::Serialize;

use super::entries::name_risk;
use crate::out::words::{SYSTEMS, name_system};

#[derive(Debug, Serialize)]
pub struct RuleEntry {
    pub id: String,
    pub name: String,
    pub family: &'static str,
    pub risk: &'static str,
    pub systems: Vec<String>,
    pub paths: Vec<PlaceEntry>,
    pub commands: Vec<CommandEntry>,
    pub source: Vec<String>,
    pub caution: Option<String>,
    pub running: Vec<String>,
    pub min_age_days: u32,
    pub unless_it_holds: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct PlaceEntry {
    pub system: String,
    pub path: String,
}

#[derive(Debug, Serialize)]
pub struct CommandEntry {
    pub system: String,
    pub command: Vec<String>,
    pub folder: String,
    pub also_changes: Vec<String>,
    pub administrator: bool,
}

impl From<&OwnerRow> for CommandEntry {
    fn from(row: &OwnerRow) -> Self {
        Self {
            system: write_system(row.system),
            command: row.list_words(),
            folder: row.write_folder(),
            also_changes: row.write_what_else_changes(),
            administrator: row.needs_administrator,
        }
    }
}

impl From<&Rule> for RuleEntry {
    fn from(rule: &Rule) -> Self {
        let systems = SYSTEMS.into_iter().filter(|system| rule.is_for(*system));
        let commands = SYSTEMS.into_iter();
        let commands = commands.filter_map(|system| rule.find_owner_row(system));
        Self {
            id: rule.id.clone(),
            name: rule.name.clone(),
            family: rule.family.name(),
            risk: name_risk(rule.risk),
            systems: systems.map(write_system).collect(),
            commands: commands.map(CommandEntry::from).collect(),
            paths: rule.places.iter().map(PlaceEntry::from).collect(),
            source: rule.sources.clone(),
            caution: rule.caution.clone(),
            running: rule.skip_if_running.clone(),
            min_age_days: rule.min_age_days,
            unless_it_holds: rule.unless_it_holds.clone(),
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
