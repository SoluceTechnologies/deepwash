use std::collections::HashMap;
use std::path::{Path, PathBuf};

use super::doubt::{Doubt, find_caution};
use super::objection::Objection;
use super::places::{Located, Places, Remark};
use super::survey::Survey;
use super::versions::is_version;
use crate::model::{FileIdentity, Risk};
use crate::platform::normalize_for_comparison;
use crate::rules::Rule;

const NEVER_LOOKED_AT: FileIdentity = FileIdentity {
    volume: 0,
    file: 0,
    created: None,
};

#[derive(Debug)]
pub struct Offer<'rules> {
    pub rule: &'rules Rule,
    pub path: PathBuf,
    pub root: PathBuf,
    pub identity: FileIdentity,
    pub objection: Option<Objection>,
    pub doubts: Vec<Doubt>,
}

pub struct Found<'rules> {
    pub offers: Vec<Offer<'rules>>,
    pub unreadable: Vec<(PathBuf, String)>,
    pub remarks: Vec<Remark>,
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
                Ok(in_use) => located = self.leave_out_versions_that_stay(located, &in_use),
                Err(reason) => {
                    located.retain(|place| is_version(&place.path));
                    refusal = Some(Objection::CurrentUnknown(reason));
                }
            }
        }
        let hidden = hidden.into_iter().map(|path| Offer::hide(rule, path));
        let offers = located.into_iter().map(|place| {
            let objection = refusal.clone();
            let objection = objection.or_else(|| self.find_objection(rule, &place.path));
            self.offer(rule, place, objection)
        });
        Found {
            offers: offers.chain(hidden).collect(),
            unreadable,
            remarks,
        }
    }

    fn offer<'rules>(
        &self,
        rule: &'rules Rule,
        place: Located,
        objection: Option<Objection>,
    ) -> Offer<'rules> {
        let are_programs_unknown = self.find_programs().is_none();
        let unknown = are_programs_unknown.then_some(Doubt::ProgramsUnknown);
        Offer {
            rule,
            path: place.path,
            root: place.root,
            identity: place.meta.identity,
            objection,
            doubts: find_caution(rule).into_iter().chain(unknown).collect(),
        }
    }

    fn find_objection(&self, rule: &Rule, path: &Path) -> Option<Objection> {
        let Some(programs) = self.find_programs() else {
            let asks_for_programs = !rule.skip_if_running.is_empty();
            return asks_for_programs.then_some(Objection::ProgramsUnknown);
        };
        let running = programs.find_named(&rule.skip_if_running);
        let running = running.map(|name| Objection::Running(name.to_string()));
        running.or_else(|| {
            let inside = programs.find_inside(path)?;
            Some(Objection::RunsInside(inside.to_string()))
        })
    }
}

impl<'rules> Offer<'rules> {
    fn hide(rule: &'rules Rule, path: PathBuf) -> Self {
        Self {
            rule,
            root: path.parent().unwrap_or(&path).to_path_buf(),
            path,
            identity: NEVER_LOOKED_AT,
            objection: Some(Objection::NeedsPermission),
            doubts: find_caution(rule).into_iter().collect(),
        }
    }

    fn weigh(&self) -> (bool, Risk) {
        (self.objection.is_some(), self.rule.risk)
    }
}

pub fn keep_the_most_careful(offers: Vec<Offer>) -> Vec<Offer> {
    let mut positions: HashMap<PathBuf, usize> = HashMap::new();
    let mut kept: Vec<Offer> = Vec::new();
    for offer in offers {
        let position = positions.entry(normalize_for_comparison(&offer.path));
        let position = *position.or_insert(kept.len());
        match kept.get_mut(position) {
            Some(first) if offer.weigh() > first.weigh() => *first = offer,
            Some(_) => {}
            None => kept.push(offer),
        }
    }
    kept
}
