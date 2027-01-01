use std::path::Path;

use super::{Application, Identifier, Locked, PackageName, Source};
use crate::safety::{System, find_protection, mark_what_holds_deepwash};

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Installed {
    pub applications: Vec<Application>,
    pub others: Vec<Application>,
    pub unreadable: Vec<SourceProblem>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceProblem {
    pub source: Option<Source>,
    pub why: String,
}

impl Installed {
    pub fn is_complete(&self) -> bool {
        self.unreadable.is_empty()
    }

    pub(super) fn failed(source: impl Into<Option<Source>>, why: impl Into<String>) -> Self {
        let mut installed = Self::default();
        installed.add_problem(source, why);
        installed
    }

    pub(super) fn add_problem(
        &mut self,
        source: impl Into<Option<Source>>,
        why: impl Into<String>,
    ) {
        let (source, why) = (source.into(), why.into());
        self.unreadable.push(SourceProblem { source, why });
    }

    pub(super) fn merge(&mut self, other: Self) {
        self.applications.extend(other.applications);
        self.others.extend(other.others);
        self.unreadable.extend(other.unreadable);
    }

    pub fn find_packages(&self, package: &PackageName) -> Vec<&Application> {
        let all = self.applications.iter().chain(&self.others);
        let of_the_source = all.filter(|found| found.source == package.source);
        let fitting = of_the_source.filter(|found| {
            let mut identifiers = found.identifiers.iter();
            identifiers.any(|identifier| match identifier {
                Identifier::Package(name) => is_called(name, &package.name, package.source),
                Identifier::SnapName(name) => *name == package.name,
                _ => false,
            })
        });
        fitting.collect()
    }

    pub(crate) fn finish(mut self, system: System, own_program: Option<&Path>) -> Self {
        for application in self.applications.iter_mut().chain(&mut self.others) {
            if let Some(own_program) = own_program {
                mark_what_holds_deepwash(system, application, own_program);
            }
            if let Some(reason) = find_protection(system, application) {
                application.locked = Some(Locked::System(reason));
            }
        }
        let by_name = |application: &Application| application.name.to_lowercase();
        self.applications.sort_by_cached_key(by_name);
        self
    }
}

fn is_called(name: &str, asked: &str, source: Source) -> bool {
    let without_architecture = name.split(':').next();
    name == asked || (source == Source::Apt && without_architecture == Some(asked))
}
