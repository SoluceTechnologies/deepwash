use super::format::{BySystem, WrittenMove, WrittenRule};
use super::words::is_variable_name;
use super::{Component, PathPattern, PathProblem, RuleProblem};
use crate::safety::System;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    pub system: System,
    pub pattern: PathPattern,
    pub moved_by: Option<MovedBy>,
    pub proof: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MovedBy {
    pub variable: String,
    pub replaces: PathPattern,
}

pub(super) fn read_places(written: &WrittenRule) -> Result<Vec<Place>, RuleProblem> {
    let mut places = Vec::new();
    for (system, paths) in written.paths.iterate() {
        if paths.is_empty() {
            return Err(RuleProblem::NoPath);
        }
        for path in paths {
            let pattern = PathPattern::read_place(system, path, written.elevated);
            places.push(Place {
                system,
                pattern: pattern.map_err(|problem| refuse_path(path, problem))?,
                moved_by: None,
                proof: written.proof.clone(),
            });
        }
    }
    if places.is_empty() {
        return Err(RuleProblem::NoPath);
    }
    check_that_no_paths_meet(&places)?;
    match &written.moved_by {
        Some(_) if written.elevated => return Err(RuleProblem::ElevatedMove),
        Some(moved_by) => add_moves(&mut places, moved_by)?,
        None if !written.proof.is_empty() => return Err(RuleProblem::ProofWithoutMove),
        None => {}
    }
    Ok(places)
}

pub(super) fn read_single_places(
    key: &'static str,
    written: &BySystem<String>,
    is_elevated: bool,
) -> Result<Vec<(System, PathPattern)>, RuleProblem> {
    let mut found = Vec::new();
    for (system, path) in written.iterate() {
        let pattern = PathPattern::read(system, path, is_elevated)
            .map_err(|problem| refuse_path(path, problem))?;
        if pattern.components().iter().any(Component::is_wildcard) {
            let path = path.clone();
            return Err(RuleProblem::SeveralPlaces { key, path });
        }
        found.push((system, pattern));
    }
    if found.is_empty() {
        return Err(RuleProblem::NoSystem(key));
    }
    Ok(found)
}

fn add_moves(places: &mut [Place], written: &WrittenMove) -> Result<(), RuleProblem> {
    let variable = &written.variable;
    if !is_variable_name(variable) {
        return Err(RuleProblem::WrongVariable(variable.clone()));
    }
    for (system, replaces) in read_single_places("moved_by.replaces", &written.replaces, false)? {
        let mut is_used = false;
        for place in places.iter_mut().filter(|place| place.system == system) {
            is_used |= place.add_move(variable, &replaces)?;
        }
        if !is_used {
            return Err(RuleProblem::ReplacesNothing(replaces.to_string()));
        }
    }
    Ok(())
}

impl Place {
    fn add_move(&mut self, variable: &str, replaces: &PathPattern) -> Result<bool, RuleProblem> {
        let Some(below) = self.pattern.list_components_below(replaces) else {
            return Ok(false);
        };
        let is_led_by_a_name = matches!(below.first(), Some(Component::Name(_)));
        if !is_led_by_a_name && self.proof.is_empty() {
            return Err(RuleProblem::NoProof(self.pattern.to_string()));
        }
        self.moved_by = Some(MovedBy {
            variable: variable.to_string(),
            replaces: replaces.clone(),
        });
        Ok(true)
    }
}

fn check_that_no_paths_meet(places: &[Place]) -> Result<(), RuleProblem> {
    for (index, place) in places.iter().enumerate() {
        let mut earlier = places[..index].iter();
        let other = earlier.find(|other| {
            other.system == place.system
                && (place.pattern).can_reach_the_same_folder(&other.pattern, place.system)
        });
        if let Some(other) = other {
            return Err(RuleProblem::PathsThatMeet {
                path: place.pattern.to_string(),
                other: other.pattern.to_string(),
            });
        }
    }
    Ok(())
}

fn refuse_path(path: &str, problem: PathProblem) -> RuleProblem {
    let path = path.to_string();
    RuleProblem::WrongPath { path, problem }
}
