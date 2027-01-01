use std::collections::HashMap;
use std::path::{Path, PathBuf};

use super::doubt::{Doubt, find_caution};
use super::objection::Objection;
use super::places::{Located, Places, Remark};
use super::survey::Survey;
use super::versions::is_version;
use crate::model::FileIdentity;
use crate::platform::normalize_for_comparison;
use crate::rules::Rule;

const NEVER_LOOKED_AT: FileIdentity = FileIdentity {
    volume: 0,
    file: 0,
    created: None,
};

#[derive(Debug)]
pub struct Reached<'rules> {
    pub rule: &'rules Rule,
    pub path: PathBuf,
    pub root: PathBuf,
    pub identity: FileIdentity,
    pub moved_outside_by: Option<&'static str>,
    pub objection: Option<Objection>,
}

pub struct Found<'rules> {
    pub reached: Vec<Reached<'rules>>,
    pub unreadable: Vec<(PathBuf, String)>,
    pub remarks: Vec<Remark>,
}

#[derive(Debug)]
pub struct Offer<'rules> {
    pub rule: &'rules Rule,
    pub path: PathBuf,
    pub root: PathBuf,
    pub identity: FileIdentity,
    pub min_age_days: u32,
    pub objection: Option<Objection>,
    pub doubts: Vec<Doubt>,
}

impl Survey<'_> {
    pub fn search<'rules>(&self, rule: &'rules Rule) -> Found<'rules> {
        let Places {
            mut located,
            hidden,
            unreadable,
            remarks,
        } = self.locate(rule);
        let mut refusal = None;
        if let Some(versions) = rule.versions.as_ref().filter(|_| !located.is_empty()) {
            match self.find_places_in_use(rule, versions) {
                Ok(in_use) => self.mark_versions_that_stay(&mut located, &in_use),
                Err(reason) => {
                    for place in &mut located {
                        place.stays |= !is_version(&place.path);
                    }
                    refusal = Some(Objection::CurrentUnknown(reason));
                }
            }
        }
        if !located.is_empty() {
            refusal = refusal.or_else(|| self.find_running_owner(rule));
        }
        let hidden = hidden.into_iter().map(|path| Reached::hide(rule, path));
        let located = located
            .into_iter()
            .map(|place| Reached::describe(rule, place, refusal.clone()));
        Found {
            reached: located.chain(hidden).collect(),
            unreadable,
            remarks,
        }
    }

    pub fn join<'rules>(&self, reached: Vec<Reached<'rules>>) -> Vec<Offer<'rules>> {
        let mut positions: HashMap<PathBuf, usize> = HashMap::new();
        let mut folders: Vec<Vec<Reached>> = Vec::new();
        for place in reached {
            let position = positions.entry(normalize_for_comparison(&place.path));
            let position = *position.or_insert(folders.len());
            match folders.get_mut(position) {
                Some(folder) => folder.push(place),
                None => folders.push(vec![place]),
            }
        }
        let folders = folders.into_iter();
        folders.filter_map(|folder| self.decide(folder)).collect()
    }

    fn decide<'rules>(&self, reached: Vec<Reached<'rules>>) -> Option<Offer<'rules>> {
        let mut doubts = Vec::new();
        for place in &reached {
            let moved_outside = place.moved_outside_by.map(Doubt::MovedOutside);
            for doubt in find_caution(place.rule).into_iter().chain(moved_outside) {
                if !doubts.contains(&doubt) {
                    doubts.push(doubt);
                }
            }
        }
        let min_age_days = reached.iter().map(|place| place.rule.min_age_days).max()?;
        let must_stay = |place: &&Reached| place.objection == Some(Objection::MustStay);
        let decisive = reached.iter().find(must_stay);
        let decisive = decisive.or_else(|| reached.iter().find(|place| place.objection.is_some()));
        let objection = decisive.and_then(|place| place.objection.clone());
        let main = reached.into_iter().rev();
        let main = main.max_by_key(|place| place.rule.risk)?;
        let objection = objection.or_else(|| self.find_program_inside(&main.path));
        if objection.is_none() && self.find_programs().is_none() {
            doubts.push(Doubt::ProgramsUnknown);
        }
        Some(Offer {
            rule: main.rule,
            path: main.path,
            root: main.root,
            identity: main.identity,
            min_age_days,
            objection,
            doubts,
        })
    }

    fn find_running_owner(&self, rule: &Rule) -> Option<Objection> {
        if rule.skip_if_running.is_empty() {
            return None;
        }
        let Some(programs) = self.find_programs() else {
            return Some(Objection::ProgramsUnknown);
        };
        let running = programs.find_named(&rule.skip_if_running)?;
        Some(Objection::Running(running.to_string()))
    }

    fn find_program_inside(&self, path: &Path) -> Option<Objection> {
        let inside = self.find_programs()?.find_inside(path)?;
        Some(Objection::RunsInside(inside.to_string()))
    }
}

impl<'rules> Reached<'rules> {
    fn describe(rule: &'rules Rule, place: Located, refusal: Option<Objection>) -> Self {
        Self {
            rule,
            path: place.path,
            root: place.root,
            identity: place.meta.identity,
            moved_outside_by: place.moved_outside_by,
            objection: if place.stays {
                Some(Objection::MustStay)
            } else {
                refusal
            },
        }
    }

    fn hide(rule: &'rules Rule, path: PathBuf) -> Self {
        Self {
            rule,
            root: path.parent().unwrap_or(&path).to_path_buf(),
            path,
            identity: NEVER_LOOKED_AT,
            moved_outside_by: None,
            objection: Some(Objection::NeedsPermission),
        }
    }
}
