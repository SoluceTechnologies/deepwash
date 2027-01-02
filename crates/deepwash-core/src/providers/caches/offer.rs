use std::collections::HashMap;
use std::iter::repeat;
use std::path::{Path, PathBuf};

use super::doubt::{Doubt, find_caution};
use super::objection::Objection;
use super::places::{Located, Places, Remark, Stays};
use super::survey::Survey;
use super::versions::is_version;
use crate::model::FileIdentity;
use crate::platform::{Kind, normalize_for_comparison};
use crate::rules::Rule;
use crate::sanitize::clean_text;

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
    pub moved_outside_by: Option<String>,
    pub stays: Option<Stays>,
    pub is_named_by_its_own_path: bool,
    pub objection: Option<Objection>,
}

pub struct Found<'rules> {
    pub reached: Vec<Reached<'rules>>,
    pub in_use: Vec<PathBuf>,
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
        let mut targets = Vec::new();
        if let Some(versions) = &rule.versions {
            match self.find_places_in_use(rule, versions) {
                Ok(in_use) => {
                    self.mark_versions_that_stay(&mut located, &in_use);
                    targets = in_use.targets;
                }
                Err(reason) => {
                    for place in &mut located {
                        if !is_version(&place.path) {
                            place.keep_what_is_no_version();
                        }
                    }
                    refusal = Some(Objection::CurrentUnknown(reason));
                }
            }
        }
        if !located.is_empty() {
            refusal = refusal.or_else(|| self.find_running_owner(rule));
        }
        let hidden = hidden.into_iter().map(|path| Reached::hide(rule, path));
        let located = located.into_iter().map(|place| {
            let objection = refusal.clone();
            let objection = objection.or_else(|| self.find_an_only_copy(rule, &place));
            Reached::describe(rule, place, objection)
        });
        Found {
            reached: located.chain(hidden).collect(),
            in_use: targets,
            unreadable,
            remarks,
        }
    }

    pub fn join<'rules>(
        &self,
        reached: Vec<Reached<'rules>>,
        in_use: &[PathBuf],
    ) -> Vec<Offer<'rules>> {
        let around = find_folders_around_what_stays(&reached, in_use);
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
        let offers = folders.filter_map(|folder| self.decide(leave_out_who_keeps_it(folder)));
        let offers = offers.map(|mut offer| {
            let held = around.get(&normalize_for_comparison(&offer.path));
            let held = held.map(|held| Objection::HoldsWhatStays(held.clone()));
            offer.objection = offer.objection.or(held);
            offer
        });
        offers.collect()
    }

    fn decide<'rules>(&self, reached: Vec<Reached<'rules>>) -> Option<Offer<'rules>> {
        let mut doubts = Vec::new();
        for place in &reached {
            let moved_outside = place.moved_outside_by.clone().map(Doubt::MovedOutside);
            for doubt in find_caution(place.rule).into_iter().chain(moved_outside) {
                if !doubts.contains(&doubt) {
                    doubts.push(doubt);
                }
            }
        }
        let min_age_days = reached.iter().map(|place| place.rule.min_age_days).max()?;
        let must_stay = reached.iter().any(|place| place.stays.is_some());
        let objection = if must_stay {
            Some(Objection::MustStay)
        } else {
            reached.iter().find_map(|place| place.objection.clone())
        };
        let main = reached.into_iter().rev();
        let main = main.max_by_key(|place| place.rule.risk)?;
        let objection = objection.or_else(|| self.find_program_inside(&main.path));
        let shared_with = self.find_variable_that_leads_around(&main.path);
        doubts.extend(shared_with.map(Doubt::SharedWith));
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

    pub fn find_running_owner(&self, rule: &Rule) -> Option<Objection> {
        if rule.skip_if_running.is_empty() {
            return None;
        }
        let Some(programs) = self.find_programs() else {
            return Some(Objection::ProgramsUnknown);
        };
        let running = programs.find_named(&rule.skip_if_running)?;
        Some(Objection::Running(running.to_string()))
    }

    fn find_an_only_copy(&self, rule: &Rule, place: &Located) -> Option<Objection> {
        if rule.unless_it_holds.is_empty() || place.meta.kind != Kind::Dir {
            return None;
        }
        let listing = match self.list(&place.path) {
            Ok(listing) => listing,
            Err(problem) => return Some(Objection::from(problem)),
        };
        let names = listing.entries.iter();
        let names = names.map(|entry| entry.name.to_string_lossy());
        let held = names.filter(|name| rule.is_held_back_by(name)).min();
        let unreadable = listing.unreadable_entry.clone().map(Objection::Unreadable);
        held.map(|name| Objection::HoldsAnOnlyCopy(clean_text(name.as_ref().as_ref())))
            .or(unreadable)
    }

    pub fn find_program_inside(&self, path: &Path) -> Option<Objection> {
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
            stays: place.stays,
            is_named_by_its_own_path: place.is_named_by_its_own_path,
            objection: refusal,
        }
    }

    fn hide(rule: &'rules Rule, path: PathBuf) -> Self {
        Self {
            rule,
            root: path.parent().unwrap_or(&path).to_path_buf(),
            path,
            identity: NEVER_LOOKED_AT,
            moved_outside_by: None,
            stays: None,
            is_named_by_its_own_path: false,
            objection: Some(Objection::NeedsPermission),
        }
    }
}

fn find_folders_around_what_stays(
    reached: &[Reached],
    in_use: &[PathBuf],
) -> HashMap<PathBuf, PathBuf> {
    let may_be_in_use =
        |place: &Reached| matches!(place.objection, Some(Objection::CurrentUnknown(_)));
    let staying = reached.iter();
    let staying = staying.filter(|place| place.stays.is_some() || may_be_in_use(place));
    let around = staying.flat_map(|place| place.path.ancestors().skip(1).zip(repeat(&place.path)));
    let at_or_around = in_use.iter();
    let at_or_around = at_or_around.flat_map(|target| target.ancestors().zip(repeat(target)));
    around
        .chain(at_or_around)
        .map(|(folder, held)| (normalize_for_comparison(folder), held.clone()))
        .collect()
}

fn leave_out_who_keeps_it(mut reached: Vec<Reached>) -> Vec<Reached> {
    let keeps_it = |place: &Reached| place.stays == Some(Stays::ForItsOwnRule);
    let names_it = |place: &Reached| !keeps_it(place) && place.is_named_by_its_own_path;
    if reached.iter().any(names_it) {
        reached.retain(|place| !keeps_it(place));
    }
    reached
}
