use super::cache_names::find_database_beside;
use super::{Family, PathPattern, Place};
use crate::exec::{OwnerRow, find_owner_row};
use crate::model::{Method, OwnerCommand, Risk};
use crate::safety::System;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rule {
    pub id: String,
    pub name: String,
    pub family: Family,
    pub risk: Risk,
    pub caution: Option<String>,
    pub sources: Vec<String>,
    pub places: Vec<Place>,
    pub owner: Option<OwnerCommand>,
    pub skip_if_running: Vec<String>,
    pub min_age_days: u32,
    pub keep: Vec<String>,
    pub unless_it_holds: Vec<String>,
    pub versions: Option<Versions>,
    pub is_elevated: bool,
}

impl Rule {
    pub fn is_for(&self, system: System) -> bool {
        self.find_owner_row(system).is_some()
            || self.places.iter().any(|place| place.system == system)
    }

    pub fn find_owner_row(&self, system: System) -> Option<&'static OwnerRow> {
        find_owner_row(self.owner?, system)
    }

    pub(crate) fn choose_method(&self, system: System) -> Method {
        match (self.family, system) {
            (Family::Trash, System::MacOs) => Method::EmptyContents,
            _ => Method::Delete,
        }
    }

    pub fn is_ticked_by_default(&self, system: System) -> bool {
        let owner = self.find_owner_row(system);
        self.risk == Risk::Safe && owner.is_none_or(OwnerRow::may_be_preselected)
    }

    pub(crate) fn keeps(&self, name: &str) -> bool {
        let name = name.to_ascii_lowercase();
        let database = find_database_beside(&name);
        let mut kept = self.keep.iter();
        kept.any(|kept| {
            kept.eq_ignore_ascii_case(&name)
                || database.is_some_and(|database| kept.eq_ignore_ascii_case(database))
        })
    }

    pub(crate) fn is_held_back_by(&self, name: &str) -> bool {
        let name = name.to_ascii_lowercase();
        let mut beginnings = self.unless_it_holds.iter();
        beginnings.any(|beginning| name.starts_with(&beginning.to_ascii_lowercase()))
    }

    pub(crate) fn keeps_something(&self) -> bool {
        !self.keep.is_empty() || self.versions.is_some()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Versions {
    pub current: Vec<(System, PathPattern)>,
}
