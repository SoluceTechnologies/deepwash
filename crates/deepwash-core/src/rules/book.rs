use std::sync::LazyLock;

use super::files::FILES;
use super::format::WrittenApplication;
use super::read_rule::read_rule;
use super::rule_file::{APPLICATION, RULE, RuleFile, TEMPLATE, name_by_id};
use super::template::{Template, read_template};
use super::{Place, Rule, RuleError, RuleProblem, Start};
use crate::safety::System;

static EMBEDDED: LazyLock<Result<RuleBook, RuleError>> = LazyLock::new(|| RuleBook::read(FILES));

#[derive(Debug)]
pub struct RuleBook {
    rules: Vec<Rule>,
}

struct Added<'a> {
    file: &'a str,
    kind: &'static str,
    rule: Rule,
}

impl Added<'_> {
    fn name(&self) -> String {
        name_by_id(self.kind, &self.rule.id)
    }
}

impl RuleBook {
    pub fn load() -> Result<&'static Self, RuleError> {
        EMBEDDED.as_ref().map_err(Clone::clone)
    }

    pub(crate) fn read(files: &[(&str, &str)]) -> Result<Self, RuleError> {
        let files = files.iter().map(|(name, text)| RuleFile::parse(name, text));
        let files = files.collect::<Result<Vec<_>, _>>()?;
        let templates = read_templates(&files)?;
        let mut read: Vec<Added> = Vec::new();
        for file in &files {
            let rules = file.read_each(RULE, read_rule)?;
            let applications =
                file.read_each(APPLICATION, |written| read_application(written, &templates))?;
            let rules = rules.into_iter().map(|rule| (RULE, rule));
            let applications = applications.into_iter().map(|rule| (APPLICATION, rule));
            for (kind, rule) in rules.chain(applications) {
                let file = file.name;
                let added = Added { file, kind, rule };
                for first in &read {
                    check_against(&added, first)?;
                }
                read.push(added);
            }
        }
        let rules = read.into_iter().map(|added| added.rule).collect();
        Ok(Self { rules })
    }

    pub fn iterate(&self) -> impl Iterator<Item = &Rule> {
        self.rules.iter()
    }

    pub fn iterate_for(&self, system: System) -> impl Iterator<Item = &Rule> {
        self.iterate()
            .filter(move |rule| rule.places.iter().any(|place| place.system == system))
    }

    #[cfg(test)]
    pub(crate) fn split(&self, size: usize) -> Vec<Self> {
        let parts = self.rules.chunks(size).map(<[Rule]>::to_vec);
        parts.map(|rules| Self { rules }).collect()
    }

    pub(crate) fn find_around(
        &self,
        system: System,
        start: Start,
        names: &[&str],
    ) -> Option<&Rule> {
        let meets = |place: &Place| {
            place.system == system && place.pattern.is_or_holds_or_is_inside(system, start, names)
        };
        self.iterate().find(|rule| rule.places.iter().any(meets))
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

fn check_against(added: &Added, first: &Added) -> Result<(), RuleError> {
    let (file, entry) = (added.file.to_string(), added.name());
    let (first_file, first_entry) = (first.file.to_string(), first.name());
    if first.rule.id == added.rule.id {
        return Err(RuleError::RepeatedId {
            file,
            entry,
            first_entry,
            first_file,
        });
    }
    let is_held = |place: &&Place| {
        let mut others = first.rule.places.iter();
        others.any(|other| {
            other.system == place.system
                && (other.pattern).is_same_path(&place.pattern, place.system)
        })
    };
    match added.rule.places.iter().find(is_held) {
        Some(place) => Err(RuleError::RepeatedPath {
            file,
            entry,
            path: place.pattern.to_string(),
            first_entry,
            first_file,
        }),
        None => Ok(()),
    }
}
