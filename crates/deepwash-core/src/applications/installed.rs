use super::{Application, Source};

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

    pub(super) fn sort(&mut self) {
        let by_name = |application: &Application| application.name.to_lowercase();
        self.applications.sort_by_cached_key(by_name);
    }
}
