use std::ffi::OsStr;

use super::protected::is_protected_name;
use super::{ForcePermit, may_be_an_only_copy};
use crate::model::Target;

#[must_use = "a clearance is only useful to the removal that follows it"]
#[derive(Debug, PartialEq, Eq)]
pub struct Cleared {
    target: Target,
    protected_names: Vec<&'static str>,
    beginnings_of_only_copies: Vec<String>,
    force_permit: Option<ForcePermit>,
}

impl Cleared {
    pub(super) fn new(target: Target, protected_names: &[&'static str]) -> Self {
        Self {
            target,
            protected_names: protected_names.to_vec(),
            beginnings_of_only_copies: Vec::new(),
            force_permit: None,
        }
    }

    pub(super) fn with_force(self, permit: ForcePermit) -> Self {
        Self {
            force_permit: Some(permit),
            ..self
        }
    }

    pub(super) fn with_only_copies(self, beginnings: Vec<String>) -> Self {
        Self {
            beginnings_of_only_copies: beginnings,
            ..self
        }
    }

    pub fn force_permit(&self) -> Option<&ForcePermit> {
        self.force_permit.as_ref()
    }

    pub fn target(&self) -> &Target {
        &self.target
    }

    pub(crate) fn watches_for_only_copies(&self) -> bool {
        !self.beginnings_of_only_copies.is_empty()
    }

    pub(crate) fn may_be_an_only_copy(&self, name: &OsStr) -> bool {
        may_be_an_only_copy(&self.beginnings_of_only_copies, name)
    }

    pub(crate) fn protects(&self, name: &OsStr) -> bool {
        is_protected_name(&self.protected_names, name)
    }
}
