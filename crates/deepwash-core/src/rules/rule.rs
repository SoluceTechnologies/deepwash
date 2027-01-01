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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Versions {
    pub current: Vec<(System, PathPattern)>,
}
