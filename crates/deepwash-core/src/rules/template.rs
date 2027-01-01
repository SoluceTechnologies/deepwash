use super::cache_names::{find_name_that_may_hold_data, is_cache_folder};
use super::format::{BySystem, WrittenApplication, WrittenRule, WrittenTemplate};
use super::read_rule::{check_caution, check_id, read_rule, read_sources};
use super::{PathPattern, Rule, RuleProblem};
use crate::model::Risk;
use crate::safety::System;

const USER_DATA: &str = "user_data";
const CACHE_ROOT: &str = "cache_root";

pub(super) struct Template {
    pub id: String,
    risk: Risk,
    caution: Option<String>,
    sources: Vec<String>,
    user_data: Vec<String>,
    cache_root: Vec<String>,
}

pub(super) fn read_template(written: WrittenTemplate) -> Result<Template, RuleProblem> {
    check_id(&written.id)?;
    check_caution(written.risk, written.caution.as_deref())?;
    if written.user_data.is_empty() {
        return Err(RuleProblem::NoCacheFolder(USER_DATA));
    }
    check_cache_folders(&written.user_data)?;
    check_cache_folders(&written.cache_root)?;
    Ok(Template {
        sources: read_sources(&written.source)?,
        id: written.id,
        risk: written.risk,
        caution: written.caution,
        user_data: written.user_data,
        cache_root: written.cache_root,
    })
}

fn check_cache_folders(folders: &[String]) -> Result<(), RuleProblem> {
    for (index, folder) in folders.iter().enumerate() {
        refuse_data(folder)?;
        if !is_cache_folder(folder) {
            return Err(RuleProblem::NotACacheFolder(folder.clone()));
        }
        if folders[..index].contains(folder) {
            return Err(RuleProblem::RepeatedCacheFolder(folder.clone()));
        }
    }
    Ok(())
}

fn refuse_data(path: &str) -> Result<(), RuleProblem> {
    match find_name_that_may_hold_data(path) {
        Some(name) => Err(RuleProblem::MayHoldData {
            path: path.to_string(),
            name,
        }),
        None => Ok(()),
    }
}

impl Template {
    pub fn read_application(&self, written: WrittenApplication) -> Result<Rule, RuleProblem> {
        if written.skip_if_running.is_empty() {
            return Err(RuleProblem::NoProgram);
        }
        if written.user_data.iterate().next().is_none() {
            return Err(RuleProblem::NoFolder(USER_DATA));
        }
        if self.cache_root.is_empty() && written.cache_root.iterate().next().is_some() {
            return Err(RuleProblem::NothingBelow {
                key: CACHE_ROOT,
                template: self.id.clone(),
            });
        }
        let mut paths = BySystem::default();
        join(&mut paths, USER_DATA, &written.user_data, &self.user_data)?;
        join(
            &mut paths,
            CACHE_ROOT,
            &written.cache_root,
            &self.cache_root,
        )?;
        let mut rule = read_rule(WrittenRule {
            id: written.id,
            name: written.name,
            family: written.family,
            risk: self.risk,
            caution: self.caution.clone(),
            source: written.source,
            paths,
            moved_by: None,
            proof: Vec::new(),
            owner: None,
            skip_if_running: written.skip_if_running,
            min_age_days: 0,
            keep: Vec::new(),
            versions: None,
            elevated: false,
        })?;
        for source in &self.sources {
            if !rule.sources.contains(source) {
                rule.sources.push(source.clone());
            }
        }
        Ok(rule)
    }
}

fn join(
    paths: &mut BySystem<Vec<String>>,
    key: &'static str,
    folders: &BySystem<Vec<String>>,
    caches: &[String],
) -> Result<(), RuleProblem> {
    for (system, folders) in folders.iterate() {
        if folders.is_empty() {
            return Err(RuleProblem::NoFolder(key));
        }
        for folder in folders {
            check_folder(system, folder)?;
            let joined = caches.iter().map(|cache| format!("{folder}/{cache}"));
            paths.extend(system, joined);
        }
    }
    Ok(())
}

fn check_folder(system: System, folder: &str) -> Result<(), RuleProblem> {
    let pattern = PathPattern::read_place(system, folder, false);
    let pattern = pattern.map_err(|problem| RuleProblem::WrongPath {
        path: folder.to_string(),
        problem,
    })?;
    if pattern.ends_with_wildcard() {
        return Err(RuleProblem::FolderWithoutName(folder.to_string()));
    }
    refuse_data(folder)
}
