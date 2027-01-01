use std::sync::LazyLock;

use super::files::FILES;
use super::format::WrittenApplication;
use super::read_rule::read_rule;
use super::rule_file::{APPLICATION, RULE, RuleFile, TEMPLATE};
use super::template::{Template, read_template};
use super::{Place, Rule, RuleError, RuleProblem};
use crate::safety::System;

static EMBEDDED: LazyLock<Result<RuleBook, RuleError>> = LazyLock::new(|| RuleBook::read(FILES));

#[derive(Debug)]
pub struct RuleBook {
    rules: Vec<Rule>,
}

impl RuleBook {
    pub fn load() -> Result<&'static Self, RuleError> {
        EMBEDDED.as_ref().map_err(Clone::clone)
    }

    pub(crate) fn read(files: &[(&str, &str)]) -> Result<Self, RuleError> {
        let files = files.iter().map(|(name, text)| RuleFile::parse(name, text));
        let files = files.collect::<Result<Vec<_>, _>>()?;
        let templates = read_templates(&files)?;
        let mut read: Vec<(&str, Rule)> = Vec::new();
        for file in &files {
            let mut rules = file.read_each(RULE, read_rule)?;
            rules.extend(
                file.read_each(APPLICATION, |written| read_application(written, &templates))?,
            );
            let file = file.name;
            for rule in rules {
                for (first_file, first) in &read {
                    check_against(file, &rule, first_file, first)?;
                }
                read.push((file, rule));
            }
        }
        let rules = read.into_iter().map(|(_, rule)| rule).collect();
        Ok(Self { rules })
    }

    pub fn iterate(&self) -> impl Iterator<Item = &Rule> {
        self.rules.iter()
    }

    pub fn iterate_for(&self, system: System) -> impl Iterator<Item = &Rule> {
        self.iterate()
            .filter(move |rule| rule.places.iter().any(|place| place.system == system))
    }

    pub fn find(&self, id: &str) -> Option<&Rule> {
        self.iterate().find(|rule| rule.id == id)
    }
}

fn read_templates(files: &[RuleFile]) -> Result<Vec<Template>, RuleError> {
    let mut templates: Vec<Template> = Vec::new();
    for file in files {
        file.read_each(TEMPLATE, |written| {
            let template = read_template(written)?;
            if templates.iter().any(|first| first.id == template.id) {
                return Err(RuleProblem::RepeatedTemplate);
            }
            templates.push(template);
            Ok(())
        })?;
    }
    Ok(templates)
}

fn read_application(
    written: WrittenApplication,
    templates: &[Template],
) -> Result<Rule, RuleProblem> {
    let mut templates = templates.iter();
    match templates.find(|template| template.id == written.template) {
        Some(template) => template.read_application(written),
        None => Err(RuleProblem::UnknownTemplate(written.template)),
    }
}

fn check_against(file: &str, rule: &Rule, first_file: &str, first: &Rule) -> Result<(), RuleError> {
    let (file, id) = (file.to_string(), rule.id.clone());
    let first_file = first_file.to_string();
    if first.id == id {
        return Err(RuleError::RepeatedId {
            file,
            id,
            first_file,
        });
    }
    let is_held = |place: &&Place| {
        let mut others = first.places.iter();
        others.any(|other| {
            other.system == place.system
                && (other.pattern).is_same_path(&place.pattern, place.system)
        })
    };
    match rule.places.iter().find(is_held) {
        Some(place) => Err(RuleError::RepeatedPath {
            file,
            id,
            path: place.pattern.to_string(),
            first_id: first.id.clone(),
            first_file,
        }),
        None => Ok(()),
    }
}
