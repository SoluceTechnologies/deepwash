use std::slice;

use super::format::{WrittenRule, WrittenSources, WrittenVersions};
use super::place::{read_places, read_single_places};
use super::words::{is_id, is_plain_name, is_source};
use super::{Place, Rule, RuleProblem, Versions};
use crate::model::{OwnerCommand, Risk};

pub(super) fn read_rule(written: WrittenRule) -> Result<Rule, RuleProblem> {
    check_texts(&written)?;
    check_names(&written)?;
    let owner = written.owner.as_deref().map(read_owner).transpose()?;
    if owner.is_some() && written.elevated {
        return Err(RuleProblem::ElevatedOwner);
    }
    let places = if owner.is_some() && written.names_no_place() {
        Vec::new()
    } else {
        read_places(&written)?
    };
    let sources = read_sources(&written.source)?;
    if !written.keep.is_empty() {
        check_every_path_has_matches("keep", &places)?;
        check_every_path_has_one_wildcard(&places)?;
    }
    let versions = written.versions.as_ref();
    let versions = versions.map(|versions| read_versions(versions, &places, written.elevated));
    Ok(Rule {
        versions: versions.transpose()?,
        places,
        id: written.id,
        name: written.name,
        family: written.family,
        risk: written.risk,
        caution: written.caution,
        sources,
        owner,
        skip_if_running: written.skip_if_running,
        min_age_days: written.min_age_days,
        keep: written.keep,
        unless_it_holds: written.unless_it_holds,
        is_elevated: written.elevated,
    })
}

fn read_owner(name: &str) -> Result<OwnerCommand, RuleProblem> {
    OwnerCommand::find(name).ok_or_else(|| RuleProblem::UnknownOwner(name.to_string()))
}

fn check_texts(written: &WrittenRule) -> Result<(), RuleProblem> {
    check_id(&written.id)?;
    if written.name.trim().is_empty() {
        return Err(RuleProblem::EmptyText("name"));
    }
    check_caution(written.risk, written.caution.as_deref())
}

pub(super) fn check_id(id: &str) -> Result<(), RuleProblem> {
    if is_id(id) {
        return Ok(());
    }
    Err(RuleProblem::WrongId(id.to_string()))
}

pub(super) fn check_caution(risk: Risk, caution: Option<&str>) -> Result<(), RuleProblem> {
    match caution {
        Some(caution) if caution.trim().is_empty() => Err(RuleProblem::EmptyText("caution")),
        None if risk != Risk::Safe => Err(RuleProblem::NoCaution),
        _ => Ok(()),
    }
}

pub(super) fn read_sources(written: &WrittenSources) -> Result<Vec<String>, RuleProblem> {
    let sources = match written {
        WrittenSources::One(source) => slice::from_ref(source),
        WrittenSources::Several(sources) => sources,
    };
    if sources.is_empty() {
        return Err(RuleProblem::NoSource);
    }
    for (index, source) in sources.iter().enumerate() {
        if !is_source(source) {
            return Err(RuleProblem::WrongSource(source.clone()));
        }
        if sources[..index].contains(source) {
            return Err(RuleProblem::RepeatedSource(source.clone()));
        }
    }
    Ok(sources.to_vec())
}

fn check_names(written: &WrittenRule) -> Result<(), RuleProblem> {
    for (key, names) in [
        ("keep", &written.keep),
        ("proof", &written.proof),
        ("skip_if_running", &written.skip_if_running),
    ] {
        if let Some(name) = names.iter().find(|name| !is_plain_name(name)) {
            let name = name.clone();
            return Err(RuleProblem::NotAName { key, name });
        }
    }
    let mut beginnings = written.unless_it_holds.iter();
    if let Some(beginning) = beginnings.find(|beginning| !is_plain_name(beginning)) {
        return Err(RuleProblem::NotABeginning(beginning.clone()));
    }
    let mut programs = written.skip_if_running.iter();
    match programs.find(|name| name.to_ascii_lowercase().ends_with(".exe")) {
        Some(name) => Err(RuleProblem::ProgramWithExe(name.clone())),
        None => Ok(()),
    }
}

fn check_every_path_has_matches(key: &'static str, places: &[Place]) -> Result<(), RuleProblem> {
    let mut patterns = places.iter().map(|place| &place.pattern);
    if patterns.all(|pattern| pattern.ends_with_wildcard()) {
        return Ok(());
    }
    Err(RuleProblem::NoMatchToKeep(key))
}

fn check_every_path_has_one_wildcard(places: &[Place]) -> Result<(), RuleProblem> {
    for Place { pattern, .. } in places {
        let after_the_first_wildcard = pattern.list_fixed_components().len() + 1;
        if pattern.components().len() > after_the_first_wildcard {
            return Err(RuleProblem::SeveralWildcards(pattern.to_string()));
        }
    }
    Ok(())
}

fn read_versions(
    written: &WrittenVersions,
    places: &[Place],
    is_elevated: bool,
) -> Result<Versions, RuleProblem> {
    check_every_path_has_matches("versions", places)?;
    let Some(links) = &written.current else {
        return Ok(Versions {
            current: Vec::new(),
        });
    };
    let current = read_single_places("versions.current", links, is_elevated)?;
    for (system, link) in &current {
        if places.iter().all(|place| place.system != *system) {
            return Err(RuleProblem::CurrentWithoutPath(link.to_string()));
        }
    }
    Ok(Versions { current })
}
