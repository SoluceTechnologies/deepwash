use super::format::{WrittenRule, WrittenVersions};
use super::place::{read_places, read_single_places};
use super::words::{is_id, is_plain_name, is_source};
use super::{Place, Rule, RuleProblem, Versions};
use crate::model::Risk;

pub(super) fn read_rule(written: WrittenRule) -> Result<Rule, RuleProblem> {
    check_texts(&written)?;
    check_names(&written)?;
    if written.owner.is_some() {
        return Err(RuleProblem::OwnerCommand);
    }
    let places = read_places(&written)?;
    if !written.keep.is_empty() {
        check_every_path_has_matches("keep", &places)?;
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
        source: written.source,
        owner: None,
        skip_if_running: written.skip_if_running,
        min_age_days: written.min_age_days,
        keep: written.keep,
        is_elevated: written.elevated,
    })
}

fn check_texts(written: &WrittenRule) -> Result<(), RuleProblem> {
    if !is_id(&written.id) {
        return Err(RuleProblem::WrongId(written.id.clone()));
    }
    if !is_source(&written.source) {
        return Err(RuleProblem::WrongSource(written.source.clone()));
    }
    if written.name.trim().is_empty() {
        return Err(RuleProblem::EmptyText("name"));
    }
    match &written.caution {
        Some(caution) if caution.trim().is_empty() => Err(RuleProblem::EmptyText("caution")),
        None if written.risk != Risk::Safe => Err(RuleProblem::NoCaution),
        _ => Ok(()),
    }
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
    Ok(())
}

fn check_every_path_has_matches(key: &'static str, places: &[Place]) -> Result<(), RuleProblem> {
    let mut patterns = places.iter().map(|place| &place.pattern);
    if patterns.all(|pattern| pattern.ends_with_wildcard()) {
        return Ok(());
    }
    Err(RuleProblem::NoMatchToKeep(key))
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
