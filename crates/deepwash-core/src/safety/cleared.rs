use std::ffi::OsStr;

use super::protected::is_protected_name;
use crate::model::Target;

#[must_use = "a clearance is only useful to the removal that follows it"]
#[derive(Debug, PartialEq, Eq)]
pub struct Cleared {
    target: Target,
    protected_names: Vec<&'static str>,
}

impl Cleared {
    pub(super) fn new(target: Target, protected_names: &[&'static str]) -> Self {
        Self {
            target,
            protected_names: protected_names.to_vec(),
        }
    }

    pub fn target(&self) -> &Target {
        &self.target
    }

    pub(crate) fn protects(&self, name: &OsStr) -> bool {
        is_protected_name(&self.protected_names, name)
    }
}
