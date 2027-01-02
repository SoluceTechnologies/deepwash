use std::ffi::{OsStr, OsString};
use std::fmt::{self, Debug, Formatter};

#[derive(Clone, PartialEq, Eq)]
pub struct PassedOn {
    name: &'static str,
    value: OsString,
}

impl PassedOn {
    pub(crate) fn new(name: &'static str, value: OsString) -> Self {
        Self { name, value }
    }

    pub fn name(&self) -> &'static str {
        self.name
    }

    pub(crate) fn reveal(&self) -> &OsStr {
        &self.value
    }
}

impl Debug for PassedOn {
    fn fmt(&self, formatter: &mut Formatter) -> fmt::Result {
        write!(formatter, "{} (value not shown)", self.name)
    }
}
