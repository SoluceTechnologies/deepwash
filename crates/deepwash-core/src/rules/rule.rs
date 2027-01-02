use super::cache_names::find_database_beside;
use super::{Family, PathPattern, Place};
use crate::model::{OwnerCommand, Risk};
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
    pub versions: Option<Versions>,
    pub is_elevated: bool,
}

impl Rule {
    pub(crate) fn keeps(&self, name: &str) -> bool {
        let name = name.to_ascii_lowercase();
        let database = find_database_beside(&name);
        let mut kept = self.keep.iter();
        kept.any(|kept| {
            kept.eq_ignore_ascii_case(&name)
                || database.is_some_and(|database| kept.eq_ignore_ascii_case(database))
        })
    }

    pub(crate) fn keeps_something(&self) -> bool {
        !self.keep.is_empty() || self.versions.is_some()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Versions {
    pub current: Vec<(System, PathPattern)>,
}
